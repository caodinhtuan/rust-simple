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
    assert_eq!(response.headers()["content-type"], "application/json");
    let bytes = to_bytes(response.into_body(), 16 * 1024)
        .await
        .expect("small JSON response");
    serde_json::from_slice(&bytes).expect("JSON response")
}

async fn create_category(router: &Router) -> i64 {
    create_category_named(router, "Hardware").await
}

async fn create_category_named(router: &Router, name: &str) -> i64 {
    let response = request(
        router,
        "POST",
        "/api/v1/categories",
        Some(json!({ "name": name })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await["id"]
        .as_i64()
        .expect("category ID")
}
async fn create_product(
    router: &Router,
    category_id: i64,
    sku: &str,
    name: &str,
) -> Value {
    let response = request(
        router,
        "POST",
        "/api/v1/products",
        Some(json!({
            "category_id": category_id,
            "sku": sku,
            "name": name,
            "price_vnd": 1_500_000,
            "status": "active"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await
}

#[tokio::test]
async fn get_product_returns_every_field() {
    let test_app = TestApp::new().await;
    let category_id = create_category(&test_app.router).await;
    let created =
        create_product(&test_app.router, category_id, "READ-001", "Keyboard")
            .await;
    let product_id = created["id"].as_i64().expect("product ID");

    let response = request(
        &test_app.router,
        "GET",
        &format!("/api/v1/products/{product_id}"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    for field in ["id", "category_id", "sku", "name", "price_vnd", "status"] {
        assert_eq!(body[field], created[field], "field {field}");
    }
    for field in ["created_at", "updated_at"] {
        assert_eq!(body[field], created[field], "field {field}");
    }
    test_app.close().await;
}

#[tokio::test]
async fn invalid_product_id_returns_invalid_path() {
    let test_app = TestApp::new().await;
    let response =
        request(&test_app.router, "GET", "/api/v1/products/not-an-id", None)
            .await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert_eq!(read_json(response).await["error"]["code"], "invalid_path");
    test_app.close().await;
}

#[tokio::test]
async fn missing_product_returns_not_found() {
    let test_app = TestApp::new().await;
    let response =
        request(&test_app.router, "GET", "/api/v1/products/999999", None).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(read_json(response).await["error"]["code"], "not_found");
    test_app.close().await;
}

#[tokio::test]
async fn empty_product_list_uses_default_pagination() {
    let test_app = TestApp::new().await;
    let response =
        request(&test_app.router, "GET", "/api/v1/products", None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["data"], json!([]));
    assert_eq!(body["pagination"]["page"], 1);
    assert_eq!(body["pagination"]["per_page"], 20);
    assert_eq!(body["pagination"]["total"], 0);
    test_app.close().await;
}

#[tokio::test]
async fn product_list_is_ordered_and_reports_total_across_pages() {
    let test_app = TestApp::new().await;
    let category_id = create_category(&test_app.router).await;
    let first =
        create_product(&test_app.router, category_id, "READ-001", "First")
            .await;
    let second =
        create_product(&test_app.router, category_id, "READ-002", "Second")
            .await;

    let first_page = request(
        &test_app.router,
        "GET",
        "/api/v1/products?page=1&per_page=1",
        None,
    )
    .await;
    assert_eq!(first_page.status(), StatusCode::OK);
    let first_page = read_json(first_page).await;
    assert_eq!(first_page["data"][0]["id"], first["id"]);
    assert_eq!(first_page["pagination"]["total"], 2);

    let second_page = request(
        &test_app.router,
        "GET",
        "/api/v1/products?page=2&per_page=1",
        None,
    )
    .await;
    assert_eq!(second_page.status(), StatusCode::OK);
    assert_eq!(read_json(second_page).await["data"][0]["id"], second["id"]);
    test_app.close().await;
}
#[tokio::test]
async fn delete_product_returns_empty_204_then_get_and_repeat_return_404() {
    let test_app = TestApp::new().await;
    let category_id = create_category(&test_app.router).await;
    let product = create_product(
        &test_app.router,
        category_id,
        "DELETE-001",
        "To delete",
    )
    .await;
    let product_id = product["id"].as_i64().expect("product ID");
    let uri = format!("/api/v1/products/{product_id}");

    let deleted = request(&test_app.router, "DELETE", &uri, None).await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    assert!(
        to_bytes(deleted.into_body(), 1024)
            .await
            .expect("empty body")
            .is_empty()
    );

    let after = request(&test_app.router, "GET", &uri, None).await;
    assert_eq!(after.status(), StatusCode::NOT_FOUND);
    assert_eq!(read_json(after).await["error"]["code"], "not_found");
    let repeated = request(&test_app.router, "DELETE", &uri, None).await;
    assert_eq!(repeated.status(), StatusCode::NOT_FOUND);
    assert_eq!(read_json(repeated).await["error"]["code"], "not_found");
    test_app.close().await;
}

#[tokio::test]
async fn invalid_and_missing_product_ids_have_distinct_errors() {
    let test_app = TestApp::new().await;
    let invalid = request(
        &test_app.router,
        "DELETE",
        "/api/v1/products/not-an-id",
        None,
    )
    .await;
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
    assert_eq!(read_json(invalid).await["error"]["code"], "invalid_path");
    let missing =
        request(&test_app.router, "DELETE", "/api/v1/products/999999", None)
            .await;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    assert_eq!(read_json(missing).await["error"]["code"], "not_found");
    test_app.close().await;
}

#[tokio::test]
async fn product_delete_database_failure_returns_internal_error() {
    let test_app = TestApp::new().await;
    test_app.pool.close().await;
    let response =
        request(&test_app.router, "DELETE", "/api/v1/products/1", None).await;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(read_json(response).await["error"]["code"], "internal_error");
    test_app.close().await;
}
