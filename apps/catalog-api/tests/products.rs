//! Product integration tests grouped by read, update, delete, and validation behavior.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

mod common;
use common::TestApp;

#[path = "products/deletes.rs"]
mod deletes;
#[path = "products/reads.rs"]
mod reads;
#[path = "products/updates.rs"]
mod updates;
#[path = "products/validation.rs"]
mod validation;

async fn request(
    router: &Router,
    method: &str,
    uri: &str,
    body: Value,
) -> Response {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("request");
    router.clone().oneshot(request).await.expect("response")
}

async fn read_json(response: Response) -> Value {
    assert_eq!(response.headers()["content-type"], "application/json");
    let bytes = to_bytes(response.into_body(), 16 * 1024)
        .await
        .expect("small JSON response");
    serde_json::from_slice(&bytes).expect("JSON response")
}

async fn create_category(router: &Router) -> i64 {
    let response = request(
        router,
        "POST",
        "/api/v1/categories",
        json!({"name": "Hardware"}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await["id"]
        .as_i64()
        .expect("category ID")
}

fn product(category_id: i64, sku: &str, name: &str) -> Value {
    json!({
        "category_id": category_id,
        "sku": sku,
        "name": name,
        "price_vnd": 1_500_000,
        "status": "active"
    })
}

#[tokio::test]
async fn create_product_persists_normalized_row() {
    let test_app = TestApp::new().await;
    let category_id = create_category(&test_app.router).await;
    let response = request(
        &test_app.router,
        "POST",
        "/api/v1/products",
        product(category_id, " rust-001 ", "  Rust Keyboard  "),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let body = read_json(response).await;
    assert!(body["id"].as_i64().expect("product ID") > 0);
    assert_eq!(body["category_id"], category_id);
    assert_eq!(body["sku"], "RUST-001");
    assert_eq!(body["name"], "Rust Keyboard");
    assert_eq!(body["price_vnd"], 1_500_000);
    assert_eq!(body["status"], "active");
    for field in ["created_at", "updated_at"] {
        let timestamp = body[field].as_str().expect("server timestamp");
        assert!(timestamp.contains('T') && timestamp.ends_with('Z'));
    }

    let actual: (i64, String, String, i64, String, String, String) = sqlx::query_as(
        "SELECT category_id, sku, name, price_vnd, status, created_at, updated_at FROM products WHERE id = ?",
    )
    .bind(body["id"].as_i64().unwrap())
    .fetch_one(&test_app.pool)
    .await
    .expect("persisted product");
    assert_eq!(actual.0, category_id);
    assert_eq!(actual.1, "RUST-001");
    assert_eq!(actual.2, "Rust Keyboard");
    assert_eq!(actual.3, 1_500_000);
    assert_eq!(actual.4, "active");
    assert_eq!(body["created_at"], actual.5);
    assert_eq!(body["updated_at"], actual.6);
    test_app.close().await;
}
#[tokio::test]
async fn duplicate_canonical_sku_returns_conflict_without_second_row() {
    let test_app = TestApp::new().await;
    let category_id = create_category(&test_app.router).await;
    let first = request(
        &test_app.router,
        "POST",
        "/api/v1/products",
        product(category_id, "rust-001", "First"),
    )
    .await;
    assert_eq!(first.status(), StatusCode::CREATED);
    let first_body = read_json(first).await;
    let second = request(
        &test_app.router,
        "POST",
        "/api/v1/products",
        product(category_id, " RUST-001 ", "Duplicate"),
    )
    .await;
    assert_eq!(second.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(second).await["error"]["code"], "conflict");
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
        .fetch_one(&test_app.pool)
        .await
        .expect("product count");
    assert_eq!(rows, 1);
    let saved: String =
        sqlx::query_scalar("SELECT name FROM products WHERE id = ?")
            .bind(first_body["id"].as_i64().expect("ID"))
            .fetch_one(&test_app.pool)
            .await
            .expect("original product");
    assert_eq!(saved, "First");
    test_app.close().await;
}

#[tokio::test]
async fn missing_category_is_validation_error() {
    let test_app = TestApp::new().await;
    let response = request(
        &test_app.router,
        "POST",
        "/api/v1/products",
        product(999_999, "RUST-002", "Orphan"),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = read_json(response).await;
    assert_eq!(body["error"]["code"], "validation_error");
    assert_eq!(
        body["error"]["fields"]["category_id"],
        "must reference an existing category"
    );
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
        .fetch_one(&test_app.pool)
        .await
        .expect("product count");
    assert_eq!(rows, 0);
    test_app.close().await;
}

#[tokio::test]
async fn concurrent_requests_for_same_sku_create_exactly_one_product() {
    let test_app = TestApp::new().await;
    let category_id = create_category(&test_app.router).await;
    let (left, right) = tokio::join!(
        request(
            &test_app.router,
            "POST",
            "/api/v1/products",
            product(category_id, "RACE-001", "Left")
        ),
        request(
            &test_app.router,
            "POST",
            "/api/v1/products",
            product(category_id, "race-001", "Right")
        ),
    );
    let statuses = [left.status(), right.status()];
    assert!(statuses.contains(&StatusCode::CREATED));
    assert!(statuses.contains(&StatusCode::CONFLICT));
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
        .fetch_one(&test_app.pool)
        .await
        .expect("product count");
    assert_eq!(rows, 1);
    test_app.close().await;
}

#[tokio::test]
async fn invalid_product_payloads_return_422_without_inserting_rows() {
    let test_app = TestApp::new().await;
    let category_id = create_category(&test_app.router).await;
    let invalid_payloads = [
        json!({"category_id": category_id, "sku": "", "name": "Keyboard", "price_vnd": 100, "status": "active"}),
        json!({"category_id": category_id, "sku": "SKU-001", "name": "  ", "price_vnd": 100, "status": "active"}),
        json!({"category_id": 0, "sku": "SKU-001", "name": "Keyboard", "price_vnd": 100, "status": "active"}),
        json!({"category_id": category_id, "sku": "SKU-001", "name": "Keyboard", "price_vnd": -1, "status": "active"}),
        json!({"category_id": category_id, "sku": "SKU-001", "name": "Keyboard", "price_vnd": 100.5, "status": "active"}),
        json!({"category_id": category_id, "sku": "SKU-001", "name": "Keyboard", "price_vnd": 100, "status": "archived"}),
        json!({"category_id": category_id, "sku": "SKU-001", "name": "Keyboard", "price_vnd": 100, "status": "active", "unknown": true}),
        json!({"category_id": category_id, "sku": "SKU-001", "name": "Keyboard", "price_vnd": 100}),
    ];

    for payload in invalid_payloads {
        let response =
            request(&test_app.router, "POST", "/api/v1/products", payload)
                .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM products")
        .fetch_one(&test_app.pool)
        .await
        .expect("product count");
    assert_eq!(rows, 0);
    test_app.close().await;
}
