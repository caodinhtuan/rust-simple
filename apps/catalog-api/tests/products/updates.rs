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
async fn putting_current_sku_in_different_case_is_not_a_conflict() {
    let test_app = TestApp::new().await;
    let category_id = create_category(&test_app.router).await;
    let created =
        create_product(&test_app.router, category_id, "KEEP-001", "Before")
            .await;
    let product_id = created["id"].as_i64().expect("product ID");
    let response = request(
        &test_app.router,
        "PUT",
        &format!("/api/v1/products/{product_id}"),
        Some(json!({
            "category_id": category_id,
            "sku": " keep-001 ",
            "name": "After",
            "price_vnd": 500,
            "status": "active"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(read_json(response).await["sku"], "KEEP-001");
    test_app.close().await;
}

#[tokio::test]
async fn duplicate_sku_update_returns_conflict_without_mutation() {
    let test_app = TestApp::new().await;
    let category_id = create_category(&test_app.router).await;
    let _owner =
        create_product(&test_app.router, category_id, "TAKEN-001", "Owner")
            .await;
    let target =
        create_product(&test_app.router, category_id, "FREE-001", "Original")
            .await;
    let product_id = target["id"].as_i64().expect("product ID");
    let response = request(
        &test_app.router,
        "PUT",
        &format!("/api/v1/products/{product_id}"),
        Some(json!({
            "category_id": category_id,
            "sku": " taken-001 ",
            "name": "Must not persist",
            "price_vnd": 1,
            "status": "inactive"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let saved = request(
        &test_app.router,
        "GET",
        &format!("/api/v1/products/{product_id}"),
        None,
    )
    .await;
    let saved = read_json(saved).await;
    assert_eq!(saved["sku"], "FREE-001");
    assert_eq!(saved["name"], "Original");
    test_app.close().await;
}

#[tokio::test]
async fn invalid_category_update_returns_422_without_mutation() {
    let test_app = TestApp::new().await;
    let category_id = create_category(&test_app.router).await;
    let target =
        create_product(&test_app.router, category_id, "KEEP-002", "Original")
            .await;
    let product_id = target["id"].as_i64().expect("product ID");
    let response = request(
        &test_app.router,
        "PUT",
        &format!("/api/v1/products/{product_id}"),
        Some(json!({
            "category_id": 999_999,
            "sku": "KEEP-002",
            "name": "Must not persist",
            "price_vnd": 1,
            "status": "active"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let saved = request(
        &test_app.router,
        "GET",
        &format!("/api/v1/products/{product_id}"),
        None,
    )
    .await;
    assert_eq!(read_json(saved).await["name"], "Original");
    test_app.close().await;
}

#[tokio::test]
async fn put_product_replaces_fields_and_preserves_identity() {
    let test_app = TestApp::new().await;
    let old_category_id = create_category(&test_app.router).await;
    let new_category_id =
        create_category_named(&test_app.router, "Accessories").await;
    let created = create_product(
        &test_app.router,
        old_category_id,
        "UPDATE-001",
        "Old name",
    )
    .await;
    let product_id = created["id"].as_i64().expect("product ID");
    let created_sentinel = "2000-01-01T00:00:00.000Z";
    let updated_sentinel = "2001-01-01T00:00:00.000Z";
    sqlx::query(
        "UPDATE products SET created_at = ?, updated_at = ? WHERE id = ?",
    )
    .bind(created_sentinel)
    .bind(updated_sentinel)
    .bind(product_id)
    .execute(&test_app.pool)
    .await
    .expect("set deterministic timestamps");

    let response = request(
        &test_app.router,
        "PUT",
        &format!("/api/v1/products/{product_id}"),
        Some(json!({
            "category_id": new_category_id,
            "sku": "UPDATE-002",
            "name": "New name",
            "price_vnd": 2_500_000,
            "status": "inactive"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let updated = read_json(response).await;
    assert_eq!(updated["id"], product_id);
    assert_eq!(updated["category_id"], new_category_id);
    assert_eq!(updated["sku"], "UPDATE-002");
    assert_eq!(updated["name"], "New name");
    assert_eq!(updated["price_vnd"], 2_500_000);
    assert_eq!(updated["status"], "inactive");
    assert_eq!(updated["created_at"], created_sentinel);
    assert_ne!(updated["updated_at"], updated_sentinel);
    test_app.close().await;
}
