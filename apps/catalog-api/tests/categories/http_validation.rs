use axum::{
    Json,
    body::{Body, to_bytes},
    extract::rejection::JsonRejection,
    http::{Request, StatusCode},
    routing::post,
};
use catalog_api::{
    AppError, apply_body_limit, categories::model::CategoryInput,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::TestApp;

async fn validate_category(
    result: Result<Json<CategoryInput>, JsonRejection>,
) -> Result<Json<Value>, AppError> {
    let Json(input) = result.map_err(AppError::from)?;
    let validated = input.validate()?;
    Ok(Json(
        json!({"name": validated.name, "description": validated.description}),
    ))
}

async fn validate_over_http(input: Value) -> (StatusCode, Value) {
    let test_app = TestApp::new().await;
    let router = apply_body_limit(
        test_app
            .router
            .clone()
            .route("/__test/categories/validate", post(validate_category)),
    );
    let request = Request::builder()
        .method("POST")
        .uri("/__test/categories/validate")
        .header("Content-Type", "application/json")
        .body(Body::from(
            serde_json::to_vec(&input).expect("serialize input"),
        ))
        .expect("valid request");
    let response = router.oneshot(request).await.expect("service response");
    let status = response.status();
    assert_eq!(response.headers()["content-type"], "application/json");
    let bytes = to_bytes(response.into_body(), 16 * 1024)
        .await
        .expect("small response body");
    let body: Value = serde_json::from_slice(&bytes).expect("JSON response");
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(&test_app.pool)
        .await
        .expect("category count");
    assert_eq!(count, 0, "validation must not persist Category rows");
    test_app.close().await;
    (status, body)
}

#[tokio::test]
async fn invalid_category_inputs_return_uniform_validation_errors() {
    for (label, input, field) in [
        ("missing name", json!({}), None),
        ("null name", json!({"name": null}), None),
        ("wrong name type", json!({"name": 123}), None),
        (
            "wrong description type",
            json!({"name": "Rust", "description": 123}),
            None,
        ),
        (
            "unknown field",
            json!({"name": "Rust", "extra": true}),
            None,
        ),
        ("client id", json!({"name": "Rust", "id": 99}), None),
        (
            "client timestamp",
            json!({"name": "Rust", "created_at": "2026-01-01T00:00:00Z"}),
            None,
        ),
        ("blank name", json!({"name": " \t\u{3000}"}), Some("name")),
        (
            "overlong name",
            json!({"name": "ế".repeat(101)}),
            Some("name"),
        ),
        (
            "overlong description",
            json!({"name": "Rust", "description": "ế".repeat(1001)}),
            Some("description"),
        ),
    ] {
        let (status, body) = validate_over_http(input).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "case: {label}");
        assert_eq!(body["error"]["code"], "validation_error", "case: {label}");
        assert!(
            body["error"]["message"]
                .as_str()
                .is_some_and(|message| !message.is_empty())
        );
        if let Some(field) = field {
            assert!(
                body["error"]["fields"][field]
                    .as_str()
                    .is_some_and(|message| !message.is_empty())
            );
        }
    }
}

#[tokio::test]
async fn valid_category_inputs_are_normalized_without_persistence() {
    for (input, expected) in [
        (
            json!({"name": "  Rust  Book  "}),
            json!({"name": "Rust  Book", "description": null}),
        ),
        (
            json!({"name": "Rust", "description": null}),
            json!({"name": "Rust", "description": null}),
        ),
        (
            json!({"name": "Rust", "description": ""}),
            json!({"name": "Rust", "description": ""}),
        ),
        (
            json!({"name": "Rust", "description": "  notes  "}),
            json!({"name": "Rust", "description": "  notes  "}),
        ),
        (
            json!({"name": "ế".repeat(100), "description": "ế".repeat(1000)}),
            json!({"name": "ế".repeat(100), "description": "ế".repeat(1000)}),
        ),
    ] {
        let (status, body) = validate_over_http(input).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, expected);
    }
}

#[tokio::test]
async fn category_validation_fixture_is_not_a_public_endpoint() {
    let test_app = TestApp::new().await;
    let request = Request::builder()
        .method("POST")
        .uri("/__test/categories/validate")
        .body(Body::empty())
        .expect("request");
    let response = test_app
        .router
        .clone()
        .oneshot(request)
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    test_app.close().await;
}
