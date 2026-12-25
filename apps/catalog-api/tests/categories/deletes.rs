use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::TestApp;

async fn send(router: &Router, method: &str, uri: &str) -> Response {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .expect("request");
    router.clone().oneshot(request).await.expect("response")
}

async fn read_json(response: Response) -> Value {
    assert_eq!(response.headers()["content-type"], "application/json");
    let bytes = to_bytes(response.into_body(), 16 * 1024)
        .await
        .expect("small response");
    serde_json::from_slice(&bytes).expect("JSON response")
}

async fn create_category(router: &Router, name: &str) -> Value {
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/categories")
        .header("content-type", "application/json")
        .body(Body::from(json!({"name": name}).to_string()))
        .expect("create request");
    let response = router.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await
}

#[tokio::test]
async fn delete_category_returns_empty_204_then_get_and_delete_return_404() {
    let test_app = TestApp::new().await;
    let created = create_category(&test_app.router, "Delete me").await;
    let identifier = created["id"].as_i64().expect("integer ID");
    let uri = format!("/api/v1/categories/{identifier}");

    let deleted = send(&test_app.router, "DELETE", &uri).await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    let body = to_bytes(deleted.into_body(), 1024)
        .await
        .expect("empty 204 body");
    assert!(body.is_empty());

    let get_after_delete = send(&test_app.router, "GET", &uri).await;
    assert_eq!(get_after_delete.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        read_json(get_after_delete).await["error"]["code"],
        "not_found"
    );

    let repeated_delete = send(&test_app.router, "DELETE", &uri).await;
    assert_eq!(repeated_delete.status(), StatusCode::NOT_FOUND);
    assert_eq!(
        read_json(repeated_delete).await["error"]["code"],
        "not_found"
    );
    test_app.close().await;
}

#[tokio::test]
async fn deleting_missing_category_does_not_change_existing_category() {
    let test_app = TestApp::new().await;
    let created = create_category(&test_app.router, "Keep me").await;
    let identifier = created["id"].as_i64().expect("integer ID");

    let response =
        send(&test_app.router, "DELETE", "/api/v1/categories/999").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    assert_eq!(read_json(response).await["error"]["code"], "not_found");

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(&test_app.pool)
        .await
        .expect("category count");
    assert_eq!(count, 1);
    let get_existing = send(
        &test_app.router,
        "GET",
        &format!("/api/v1/categories/{identifier}"),
    )
    .await;
    assert_eq!(get_existing.status(), StatusCode::OK);
    assert_eq!(read_json(get_existing).await, created);
    test_app.close().await;
}

#[tokio::test]
async fn invalid_category_ids_return_invalid_path() {
    let test_app = TestApp::new().await;
    for identifier in ["abc", "0", "-1", "9223372036854775808"] {
        let response = send(
            &test_app.router,
            "DELETE",
            &format!("/api/v1/categories/{identifier}"),
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{identifier}");
        assert_eq!(read_json(response).await["error"]["code"], "invalid_path");
    }
    test_app.close().await;
}

#[tokio::test]
async fn delete_database_failure_returns_internal_error() {
    let test_app = TestApp::new().await;
    test_app.pool.close().await;
    let response =
        send(&test_app.router, "DELETE", "/api/v1/categories/1").await;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        read_json(response).await,
        json!({"error": {"code": "internal_error", "message": "Internal server error"}}),
    );
    test_app.close().await;
}
async fn create_product(router: &Router, category_id: i64) -> Value {
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/products")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "category_id": category_id,
                "sku": "FK-001",
                "name": "Referenced product",
                "price_vnd": 100,
                "status": "active"
            })
            .to_string(),
        ))
        .expect("create product request");
    let response = router.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await
}

#[tokio::test]
async fn category_with_product_returns_conflict_and_preserves_both_rows() {
    let test_app = TestApp::new().await;
    let category = create_category(&test_app.router, "Referenced").await;
    let category_id = category["id"].as_i64().expect("category ID");
    let product = create_product(&test_app.router, category_id).await;
    let product_id = product["id"].as_i64().expect("product ID");

    let response = send(
        &test_app.router,
        "DELETE",
        &format!("/api/v1/categories/{category_id}"),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(response).await["error"]["code"], "conflict");

    let category_after = send(
        &test_app.router,
        "GET",
        &format!("/api/v1/categories/{category_id}"),
    )
    .await;
    let product_after = send(
        &test_app.router,
        "GET",
        &format!("/api/v1/products/{product_id}"),
    )
    .await;
    assert_eq!(category_after.status(), StatusCode::OK);
    assert_eq!(product_after.status(), StatusCode::OK);
    let category_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM categories WHERE id = ?")
            .bind(category_id)
            .fetch_one(&test_app.pool)
            .await
            .expect("category count");
    let product_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM products WHERE id = ?")
            .bind(product_id)
            .fetch_one(&test_app.pool)
            .await
            .expect("product count");
    assert_eq!(category_count, 1);
    assert_eq!(product_count, 1);
    test_app.close().await;
}
#[tokio::test]
async fn category_can_be_deleted_after_its_product_is_deleted() {
    let test_app = TestApp::new().await;
    let category =
        create_category(&test_app.router, "Delete after product").await;
    let category_id = category["id"].as_i64().expect("category ID");
    let product = create_product(&test_app.router, category_id).await;
    let product_id = product["id"].as_i64().expect("product ID");

    let product_deleted = send(
        &test_app.router,
        "DELETE",
        &format!("/api/v1/products/{product_id}"),
    )
    .await;
    assert_eq!(product_deleted.status(), StatusCode::NO_CONTENT);
    let category_deleted = send(
        &test_app.router,
        "DELETE",
        &format!("/api/v1/categories/{category_id}"),
    )
    .await;
    assert_eq!(category_deleted.status(), StatusCode::NO_CONTENT);
    test_app.close().await;
}
