use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::TestApp;

async fn request(
    router: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> Response {
    let mut builder = Request::builder().method(method).uri(uri);
    let request_body = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    router
        .clone()
        .oneshot(builder.body(request_body).expect("request"))
        .await
        .expect("response")
}

async fn read_json(response: Response) -> Value {
    let bytes = to_bytes(response.into_body(), 128 * 1024)
        .await
        .expect("bounded response");
    serde_json::from_slice(&bytes).expect("JSON response")
}

async fn create_category(
    router: &Router,
    name: &str,
    description: &str,
) -> Value {
    let response = request(
        router,
        "POST",
        "/api/v1/categories",
        Some(json!({"name": name, "description": description})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await
}

async fn create_product(
    router: &Router,
    category_id: i64,
    sku: &str,
    name: &str,
    status: &str,
) -> Value {
    let response = request(
        router,
        "POST",
        "/api/v1/products",
        Some(json!({
            "category_id": category_id,
            "sku": sku,
            "name": name,
            "price_vnd": 100,
            "status": status
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await
}

#[tokio::test]
async fn category_search_paginates_three_pages_in_stable_id_order() {
    let test_app = TestApp::new().await;
    let mut expected_ids = Vec::new();
    for index in 1..=5 {
        let created = create_category(
            &test_app.router,
            &format!("Rust {index}"),
            "language",
        )
        .await;
        expected_ids.push(created["id"].as_i64().expect("category ID"));
    }

    let mut actual_ids = Vec::new();
    for page in 1..=3 {
        let response = request(
            &test_app.router,
            "GET",
            &format!("/api/v1/categories?page={page}&per_page=2&q=%20rust%20"),
            None,
        )
        .await;
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "{}",
            read_json(response).await
        );
        let body = read_json(response).await;
        assert_eq!(body["pagination"]["total"], 5);
        assert_eq!(body["pagination"]["page"], page);
        actual_ids.extend(
            body["data"]
                .as_array()
                .expect("category list")
                .iter()
                .map(|item| item["id"].as_i64().expect("category ID")),
        );
    }
    assert_eq!(actual_ids, expected_ids);

    let empty_page = request(
        &test_app.router,
        "GET",
        "/api/v1/categories?page=4&per_page=2&q=rust",
        None,
    )
    .await;
    let empty_body = read_json(empty_page).await;
    assert_eq!(empty_body["data"], json!([]));
    assert_eq!(empty_body["pagination"]["total"], 5);

    let description_match =
        create_category(&test_app.router, "Go", "Rust backend").await;
    let description_search = request(
        &test_app.router,
        "GET",
        "/api/v1/categories?q=backend",
        None,
    )
    .await;
    let description_body = read_json(description_search).await;
    assert_eq!(description_body["pagination"]["total"], 1);
    assert_eq!(description_body["data"][0]["id"], description_match["id"]);
    test_app.close().await;
}

#[tokio::test]
async fn product_filters_combine_category_status_and_trimmed_search() {
    let test_app = TestApp::new().await;
    let category =
        create_category(&test_app.router, "Laptops", "computers").await;
    let category_id = category["id"].as_i64().expect("category ID");
    let other_category =
        create_category(&test_app.router, "Accessories", "devices").await;
    let other_category_id = other_category["id"].as_i64().expect("category ID");
    let expected = create_product(
        &test_app.router,
        category_id,
        "RUST-001",
        "Rust Book Laptop",
        "active",
    )
    .await;
    create_product(
        &test_app.router,
        category_id,
        "RUST-002",
        "Rust Keyboard",
        "inactive",
    )
    .await;
    let sku_only_match = create_product(
        &test_app.router,
        other_category_id,
        "SKU-RUST-ONLY",
        "Mechanical Keyboard",
        "active",
    )
    .await;

    let response = request(
        &test_app.router,
        "GET",
        &format!("/api/v1/products?q=%20rust%20&category_id={category_id}&status=active"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["pagination"]["total"], 1);
    assert_eq!(body["data"].as_array().expect("product list").len(), 1);
    assert_eq!(body["data"][0]["id"], expected["id"]);

    let sku_search = request(
        &test_app.router,
        "GET",
        &format!("/api/v1/products?q=RUST-ONLY&category_id={other_category_id}&status=active"),
        None,
    )
    .await;
    let sku_body = read_json(sku_search).await;
    assert_eq!(sku_body["pagination"]["total"], 1);
    assert_eq!(sku_body["data"][0]["id"], sku_only_match["id"]);

    for invalid_query in [
        "/api/v1/products?category_id=0".to_owned(),
        "/api/v1/products?status=archived".to_owned(),
        "/api/v1/products?page=1&per_page=151".to_owned(),
    ] {
        let invalid =
            request(&test_app.router, "GET", &invalid_query, None).await;
        assert_eq!(
            invalid.status(),
            StatusCode::BAD_REQUEST,
            "{invalid_query}"
        );
        assert_eq!(read_json(invalid).await["error"]["code"], "invalid_query");
    }
    test_app.close().await;
}

#[tokio::test]
async fn category_search_treats_like_wildcards_quotes_and_sql_as_literal_data()
{
    let test_app = TestApp::new().await;
    let literal =
        create_category(&test_app.router, "100%_Rust!", "quote ' data").await;
    create_category(&test_app.router, "100xxRust!", "unrelated").await;

    for (search, expected_total) in [
        ("%25", 1),
        ("%5F", 1),
        ("quote%20%27%20data", 1),
        ("%27%20OR%201%3D1%20--", 0),
    ] {
        let response = request(
            &test_app.router,
            "GET",
            &format!("/api/v1/categories?q={search}"),
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = read_json(response).await;
        assert_eq!(body["pagination"]["total"], expected_total);
        if expected_total == 1 {
            assert_eq!(body["data"][0]["id"], literal["id"]);
        }
    }

    let blank =
        request(&test_app.router, "GET", "/api/v1/categories?q=%20%20", None)
            .await;
    assert_eq!(read_json(blank).await["pagination"]["total"], 2);
    test_app.close().await;
}
