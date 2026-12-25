use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::TestApp;

async fn send(
    router: &Router,
    method: &str,
    uri: &str,
    content_type: Option<&str>,
    body: String,
) -> Response {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(content_type) = content_type {
        builder = builder.header("content-type", content_type);
    }
    let request = builder.body(Body::from(body)).expect("request");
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
    let response = send(
        router,
        "POST",
        "/api/v1/categories",
        Some("application/json"),
        json!({"name": name, "description": "Original description"})
            .to_string(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    read_json(response).await
}

async fn put_category(
    router: &Router,
    identifier: i64,
    input: Value,
) -> Response {
    send(
        router,
        "PUT",
        &format!("/api/v1/categories/{identifier}"),
        Some("application/json"),
        input.to_string(),
    )
    .await
}

async fn get_category(router: &Router, identifier: i64) -> Value {
    let response = send(
        router,
        "GET",
        &format!("/api/v1/categories/{identifier}"),
        None,
        String::new(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    read_json(response).await
}

#[tokio::test]
async fn update_category_replaces_fields_and_assigns_timestamp() {
    let test_app = TestApp::new().await;
    let created = create_category(&test_app.router, "Before").await;
    let identifier = created["id"].as_i64().expect("integer ID");
    // Sentinel giúp chứng minh UPDATE gán timestamp mới mà không chờ đồng hồ.
    let sentinel = "2000-01-01T00:00:00.000Z";
    sqlx::query("UPDATE categories SET updated_at = ? WHERE id = ?")
        .bind(sentinel)
        .bind(identifier)
        .execute(&test_app.pool)
        .await
        .expect("set old timestamp");

    let response = put_category(
        &test_app.router,
        identifier,
        json!({"name": "  After  ", "description": "New description"}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let updated = read_json(response).await;
    assert_eq!(updated["id"], created["id"]);
    assert_eq!(updated["created_at"], created["created_at"]);
    assert_eq!(updated["name"], "After");
    assert_eq!(updated["description"], "New description");
    let timestamp = updated["updated_at"].as_str().expect("timestamp");
    assert_ne!(timestamp, sentinel);
    assert!(timestamp.contains('T') && timestamp.ends_with('Z'));
    let actual: (String, Option<String>, String, String, bool) = sqlx::query_as(
        "SELECT name, description, created_at, updated_at, julianday(updated_at) IS NOT NULL FROM categories WHERE id = ?",
    ).bind(identifier).fetch_one(&test_app.pool).await.expect("persisted update");
    assert_eq!(updated["name"], actual.0);
    assert_eq!(updated["description"], json!(actual.1));
    assert_eq!(updated["created_at"], actual.2);
    assert_eq!(updated["updated_at"], actual.3);
    assert!(actual.4);
    assert_eq!(get_category(&test_app.router, identifier).await, updated);
    test_app.close().await;
}

#[tokio::test]
async fn put_replaces_optional_description_and_allows_own_name() {
    let test_app = TestApp::new().await;
    let created = create_category(&test_app.router, "Rust").await;
    let identifier = created["id"].as_i64().expect("integer ID");
    for input in [
        json!({"name": "  Rust  "}),
        json!({"name": "Rust", "description": ""}),
        json!({"name": "Rust", "description": "  keep spaces  "}),
        json!({"name": "Rust", "description": null}),
    ] {
        let expected_description =
            input.get("description").cloned().unwrap_or(Value::Null);
        let response = put_category(&test_app.router, identifier, input).await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = read_json(response).await;
        assert_eq!(body["name"], "Rust");
        assert_eq!(body["description"], expected_description);
        assert_eq!(body["created_at"], created["created_at"]);
        assert_eq!(get_category(&test_app.router, identifier).await, body);
    }
    test_app.close().await;
}

#[tokio::test]
async fn duplicate_update_returns_conflict_without_mutation() {
    let test_app = TestApp::new().await;
    let first = create_category(&test_app.router, "Rust").await;
    let second = create_category(&test_app.router, "SQL").await;
    let first_id = first["id"].as_i64().expect("ID");
    let second_id = second["id"].as_i64().expect("ID");
    let response = put_category(
        &test_app.router,
        second_id,
        json!({"name": "  Rust  ", "description": "must not be saved"}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(read_json(response).await["error"]["code"], "conflict");
    assert_eq!(get_category(&test_app.router, first_id).await, first);
    assert_eq!(get_category(&test_app.router, second_id).await, second);
    test_app.close().await;
}

#[tokio::test]
async fn invalid_updates_leave_existing_row_unchanged() {
    let test_app = TestApp::new().await;
    let created = create_category(&test_app.router, "Original").await;
    let identifier = created["id"].as_i64().expect("ID");
    for input in [
        json!({}),
        json!({"description": "missing name"}),
        json!({"name": 7}),
        json!({"name": "  "}),
        json!({"name": "x".repeat(101)}),
        json!({"name": "Valid", "description": "x".repeat(1001)}),
        json!({"name": "Valid", "description": false}),
        json!({"name": "Valid", "id": 42}),
        json!({"name": "Valid", "created_at": "client"}),
        json!({"name": "Valid", "updated_at": "client"}),
    ] {
        let response = put_category(&test_app.router, identifier, input).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(
            read_json(response).await["error"]["code"],
            "validation_error"
        );
        assert_eq!(get_category(&test_app.router, identifier).await, created);
    }
    test_app.close().await;
}

#[tokio::test]
async fn invalid_or_missing_ids_do_not_insert_records() {
    let test_app = TestApp::new().await;
    for (identifier, status, code) in [
        ("abc", StatusCode::BAD_REQUEST, "invalid_path"),
        ("0", StatusCode::BAD_REQUEST, "invalid_path"),
        ("-1", StatusCode::BAD_REQUEST, "invalid_path"),
        (
            "9223372036854775808",
            StatusCode::BAD_REQUEST,
            "invalid_path",
        ),
        ("999", StatusCode::NOT_FOUND, "not_found"),
    ] {
        let response = send(
            &test_app.router,
            "PUT",
            &format!("/api/v1/categories/{identifier}"),
            Some("application/json"),
            json!({"name": "Valid"}).to_string(),
        )
        .await;
        assert_eq!(response.status(), status, "{identifier}");
        assert_eq!(read_json(response).await["error"]["code"], code);
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(&test_app.pool)
        .await
        .expect("count");
    assert_eq!(count, 0);
    test_app.close().await;
}

#[tokio::test]
async fn rejected_bodies_leave_existing_row_unchanged() {
    let test_app = TestApp::new().await;
    let created = create_category(&test_app.router, "Original").await;
    let identifier = created["id"].as_i64().expect("ID");
    for (content_type, body, status, code) in [
        (
            Some("application/json"),
            "{",
            StatusCode::BAD_REQUEST,
            "invalid_json",
        ),
        (
            None,
            "{}",
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
        ),
        (
            Some("text/plain"),
            "{}",
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
        ),
    ] {
        let response = send(
            &test_app.router,
            "PUT",
            &format!("/api/v1/categories/{identifier}"),
            content_type,
            body.to_owned(),
        )
        .await;
        assert_eq!(response.status(), status);
        assert_eq!(read_json(response).await["error"]["code"], code);
        assert_eq!(get_category(&test_app.router, identifier).await, created);
    }
    test_app.close().await;
}

#[tokio::test]
async fn update_database_failure_returns_internal_error() {
    let test_app = TestApp::new().await;
    test_app.pool.close().await;
    let response =
        put_category(&test_app.router, 1, json!({"name": "Valid"})).await;
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(
        read_json(response).await,
        json!({"error": {"code": "internal_error", "message": "Internal server error"}}),
    );
    test_app.close().await;
}
