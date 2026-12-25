//! Category integration tests grouped by read, update, delete, and validation behavior.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use catalog_api::{app_with_cors_origin, db};
use serde_json::{Value, json};
use tower::ServiceExt;

mod common;
use common::TestApp;

#[path = "categories/deletes.rs"]
mod deletes;
#[path = "categories/http_validation.rs"]
mod http_validation;
#[path = "categories/model_validation.rs"]
mod model_validation;
#[path = "categories/reads.rs"]
mod reads;
#[path = "categories/updates.rs"]
mod updates;

async fn post_category(router: &Router, input: Value) -> Response {
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/categories")
        .header("Content-Type", "application/json")
        .body(Body::from(
            serde_json::to_vec(&input).expect("serialize input"),
        ))
        .expect("request");
    router
        .clone()
        .oneshot(request)
        .await
        .expect("service response")
}

async fn read_json(response: Response) -> Value {
    assert_eq!(response.headers()["content-type"], "application/json");
    let bytes = to_bytes(response.into_body(), 16 * 1024)
        .await
        .expect("small body");
    serde_json::from_slice(&bytes).expect("JSON response")
}

#[tokio::test]
async fn create_category_persists_record() {
    let test_app = TestApp::new().await;
    let response = post_category(
        &test_app.router,
        json!({"name": "Rust", "description": "Learning"}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let body = read_json(response).await;
    let identifier = body["id"].as_i64().expect("generated integer ID");
    assert!(identifier > 0);
    assert_eq!(body["name"], "Rust");
    assert_eq!(body["description"], "Learning");
    for field in ["created_at", "updated_at"] {
        let timestamp = body[field].as_str().expect("server timestamp");
        assert!(timestamp.contains('T') && timestamp.ends_with('Z'));
    }
    let actual: (String, Option<String>, String, String) = sqlx::query_as(
        "SELECT name, description, created_at, updated_at FROM categories WHERE id = ?",
    )
    .bind(identifier)
    .fetch_one(&test_app.pool)
    .await
    .expect("persisted row");
    assert_eq!(actual.0, "Rust");
    assert_eq!(actual.1.as_deref(), Some("Learning"));
    assert_eq!(body["created_at"], actual.2);
    assert_eq!(body["updated_at"], actual.3);
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM categories WHERE julianday(created_at) IS NOT NULL AND julianday(updated_at) IS NOT NULL",
    ).fetch_one(&test_app.pool).await.expect("valid timestamps");
    assert_eq!(count, 1);
    test_app.close().await;
}

#[tokio::test]
async fn create_category_normalizes_name_and_preserves_description() {
    let test_app = TestApp::new().await;
    for (name, description) in [
        ("  Rust  Book  ", None),
        ("\u{3000}Notes\t", Some("  description  ")),
        ("Empty", Some("")),
    ] {
        let response = post_category(
            &test_app.router,
            json!({"name": name, "description": description}),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        let body = read_json(response).await;
        assert_eq!(body["name"], name.trim());
        assert_eq!(body["description"], json!(description));
        let actual: (String, Option<String>) = sqlx::query_as(
            "SELECT name, description FROM categories WHERE id = ?",
        )
        .bind(body["id"].as_i64().expect("id"))
        .fetch_one(&test_app.pool)
        .await
        .expect("stored normalized row");
        assert_eq!(
            actual,
            (name.trim().to_owned(), description.map(str::to_owned))
        );
    }
    test_app.close().await;
}

#[tokio::test]
async fn duplicate_category_name_after_trim_returns_conflict() {
    let test_app = TestApp::new().await;
    let first = post_category(
        &test_app.router,
        json!({"name": "Rust", "description": "Original"}),
    )
    .await;
    assert_eq!(first.status(), StatusCode::CREATED);
    let duplicate = post_category(
        &test_app.router,
        json!({"name": "  Rust  ", "description": "Changed"}),
    )
    .await;
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);
    let body = read_json(duplicate).await;
    assert_eq!(body["error"]["code"], "conflict");
    let rows: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT name, description FROM categories")
            .fetch_all(&test_app.pool)
            .await
            .expect("remaining rows");
    assert_eq!(rows, vec![("Rust".to_owned(), Some("Original".to_owned()))]);
    test_app.close().await;
}

#[tokio::test]
async fn invalid_category_payloads_do_not_insert_rows() {
    let test_app = TestApp::new().await;
    for input in [
        json!({}),
        json!({"name": 123}),
        json!({"name": " \t\u{3000}"}),
        json!({"name": "ế".repeat(101)}),
        json!({"name": "Rust", "description": "ế".repeat(1001)}),
        json!({"name": "Rust", "id": 99}),
        json!({"name": "Rust", "created_at": "2026-01-01T00:00:00Z"}),
    ] {
        let response = post_category(&test_app.router, input).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = read_json(response).await;
        assert_eq!(body["error"]["code"], "validation_error");
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(&test_app.pool)
        .await
        .expect("count");
    assert_eq!(count, 0);
    test_app.close().await;
}

#[tokio::test]
async fn create_category_maps_json_and_media_type_rejections() {
    let test_app = TestApp::new().await;
    for (content_type, payload, status, code) in [
        (
            Some("application/json"),
            "{",
            StatusCode::BAD_REQUEST,
            "invalid_json",
        ),
        (
            None,
            r#"{"name":"Rust"}"#,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
        ),
        (
            Some("text/plain"),
            r#"{"name":"Rust"}"#,
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
        ),
    ] {
        let mut request =
            Request::builder().method("POST").uri("/api/v1/categories");
        if let Some(content_type) = content_type {
            request = request.header("Content-Type", content_type);
        }
        let request = request.body(Body::from(payload)).expect("request");
        let response = test_app
            .router
            .clone()
            .oneshot(request)
            .await
            .expect("response");
        assert_eq!(response.status(), status);
        let body = read_json(response).await;
        assert_eq!(body["error"]["code"], code);
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(&test_app.pool)
        .await
        .expect("count");
    assert_eq!(count, 0);
    test_app.close().await;
}

#[tokio::test]
async fn created_category_survives_database_reopen() {
    let directory = tempfile::tempdir().expect("temp directory");
    let path = directory.path().join("test.db");
    let pool = db::connect(&path).await.expect("connect");
    db::migrate(&pool).await.expect("migrate");
    let router = app_with_cors_origin(
        pool.clone(),
        axum::http::HeaderValue::from_static("http://127.0.0.1:8080"),
    );
    let response = post_category(&router, json!({"name": "Persistent"})).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let body = read_json(response).await;
    let identifier = body["id"].as_i64().expect("id");
    drop(router);
    pool.close().await;

    let reopened = db::connect(&path).await.expect("reopen");
    db::migrate(&reopened).await.expect("rerun migrations");
    let actual: (String, Option<String>) =
        sqlx::query_as("SELECT name, description FROM categories WHERE id = ?")
            .bind(identifier)
            .fetch_one(&reopened)
            .await
            .expect("persistent row");
    assert_eq!(actual, ("Persistent".to_owned(), None));
    reopened.close().await;
}
