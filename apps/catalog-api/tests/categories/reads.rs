use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::TestApp;

async fn get(router: &Router, uri: &str) -> Response {
    let request = Request::builder()
        .uri(uri)
        .body(Body::empty())
        .expect("GET request");
    router.clone().oneshot(request).await.expect("response")
}

async fn read_json(response: Response) -> Value {
    assert_eq!(response.headers()["content-type"], "application/json");
    let bytes = to_bytes(response.into_body(), 128 * 1024)
        .await
        .expect("bounded response");
    serde_json::from_slice(&bytes).expect("JSON response")
}

async fn create_category(router: &Router, name: &str) -> Value {
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/categories")
        .header("content-type", "application/json")
        .body(Body::from(json!({"name": name}).to_string()))
        .expect("POST request");
    let response = router.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await
}

#[tokio::test]
async fn get_category_returns_created_record() {
    let test_app = TestApp::new().await;
    let created = create_category(&test_app.router, "Rust").await;
    let identifier = created["id"].as_i64().expect("integer ID");
    let response = get(
        &test_app.router,
        &format!("/api/v1/categories/{identifier}"),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(read_json(response).await, created);
    test_app.close().await;
}
#[tokio::test]
async fn missing_category_returns_not_found() {
    let test_app = TestApp::new().await;
    let response = get(&test_app.router, "/api/v1/categories/999").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(read_json(response).await["error"]["code"], "not_found");
    test_app.close().await;
}

#[tokio::test]
async fn invalid_category_ids_return_invalid_path() {
    let test_app = TestApp::new().await;
    for identifier in ["abc", "0", "-1", "9223372036854775808"] {
        let response = get(
            &test_app.router,
            &format!("/api/v1/categories/{identifier}"),
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{identifier}");
        assert_eq!(read_json(response).await["error"]["code"], "invalid_path");
    }
    test_app.close().await;
}

#[tokio::test]
async fn database_failure_is_not_record_not_found() {
    let test_app = TestApp::new().await;
    test_app.pool.close().await;
    let response = get(&test_app.router, "/api/v1/categories/1").await;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        read_json(response).await,
        json!({"error": {"code": "internal_error", "message": "Internal server error"}}),
    );
    test_app.close().await;
}

#[tokio::test]
async fn empty_list_has_default_pagination() {
    let test_app = TestApp::new().await;
    let response = get(&test_app.router, "/api/v1/categories").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        read_json(response).await,
        json!({"data": [], "pagination": {"page": 1, "per_page": 20, "total": 0}}),
    );
    test_app.close().await;
}

#[tokio::test]
async fn list_orders_by_id_and_paginates() {
    let test_app = TestApp::new().await;
    let mut created = Vec::new();
    for name in ["Zebra", "Alpha", "Middle"] {
        created.push(create_category(&test_app.router, name).await);
    }
    for (page, expected) in [
        (1, json!([created[0], created[1]])),
        (2, json!([created[2]])),
        (3, json!([])),
    ] {
        let response = get(
            &test_app.router,
            &format!("/api/v1/categories?page={page}&per_page=2"),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            read_json(response).await,
            json!({"data": expected, "pagination": {"page": page, "per_page": 2, "total": 3}}),
        );
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(&test_app.pool)
        .await
        .expect("count after GET");
    assert_eq!(count, 3);
    test_app.close().await;
}

#[tokio::test]
async fn invalid_pagination_returns_invalid_query() {
    let test_app = TestApp::new().await;
    for query in [
        "page=0",
        "page=-1",
        "page=abc",
        "page=1000001",
        "page=4294967296",
        "page=",
        "per_page=0",
        "per_page=-1",
        "per_page=151",
        "per_page=abc",
        "per_page=",
        "page=1.5",
    ] {
        let response =
            get(&test_app.router, &format!("/api/v1/categories?{query}")).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{query}");
        assert_eq!(read_json(response).await["error"]["code"], "invalid_query");
    }
    test_app.close().await;
}

#[tokio::test]
async fn pagination_accepts_maximum_bounds_without_overflow() {
    let test_app = TestApp::new().await;
    let response = get(
        &test_app.router,
        "/api/v1/categories?page=1000000&per_page=150",
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        read_json(response).await,
        json!({"data": [], "pagination": {"page": 1000000, "per_page": 150, "total": 0}}),
    );
    test_app.close().await;
}
