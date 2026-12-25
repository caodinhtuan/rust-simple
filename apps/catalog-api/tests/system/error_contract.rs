use axum::{
    Json,
    body::{Body, to_bytes},
    extract::{
        Path, Query,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::{Request, StatusCode},
    response::Response,
    routing::{get, post},
};
use catalog_api::{AppError, MAX_BODY_BYTES, apply_body_limit};
use serde::Deserialize;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::TestApp;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NameInput {
    name: String,
}

async fn accept_name(
    result: Result<Json<NameInput>, JsonRejection>,
) -> Result<Json<Value>, AppError> {
    let Json(payload) = result.map_err(AppError::from)?;
    // Chỉ fixture kiểm tra fields envelope, chưa thay thế validation Category thật.
    if payload.name.trim().is_empty() {
        return Err(AppError::validation_field("name", "must not be blank"));
    }
    Ok(Json(json!({"name": payload.name})))
}

async fn accept_id(
    result: Result<Path<i64>, PathRejection>,
) -> Result<Json<Value>, AppError> {
    let Path(identifier) = result.map_err(AppError::from)?;
    if identifier <= 0 {
        return Err(AppError::InvalidPath);
    }
    Ok(Json(json!({"id": identifier})))
}

#[derive(Deserialize)]
struct PageQuery {
    page: Option<u32>,
    per_page: Option<u32>,
}

async fn accept_page(
    result: Result<Query<PageQuery>, QueryRejection>,
) -> Result<Json<Value>, AppError> {
    let Query(query) = result.map_err(AppError::from)?;
    let page = query.page.unwrap_or(1);
    let per_page = query.per_page.unwrap_or(20);
    if !(1..=1_000_000).contains(&page) || !(1..=100).contains(&per_page) {
        return Err(AppError::InvalidQuery);
    }
    Ok(Json(json!({"page": page, "per_page": per_page})))
}

async fn record_missing() -> AppError {
    AppError::NotFound
}

async fn conflict() -> AppError {
    AppError::Conflict
}

async fn internal() -> AppError {
    let cause = std::io::Error::other("SQL SELECT secret; /private/catalog.db");
    AppError::Internal(Box::new(cause))
}

async fn database_busy() -> AppError {
    AppError::DatabaseBusy
}

async fn fixture_app() -> TestApp {
    let mut test_app = TestApp::new().await;
    // Thêm test routes TRƯỚC khi áp limit: layers không tự phủ route thêm sau đó.
    test_app.router = apply_body_limit(
        test_app
            .router
            .route("/__test/name", post(accept_name))
            .route("/__test/ids/{id}", get(accept_id))
            .route("/__test/page", get(accept_page))
            .route("/__test/missing", get(record_missing))
            .route("/__test/conflict", get(conflict))
            .route("/__test/internal", get(internal))
            .route("/__test/database-busy", get(database_busy))
            .route("/__test/missing-path", get(accept_id)),
    );
    test_app
}

async fn send_json(body: String) -> Response {
    let request = Request::builder()
        .method("POST")
        .uri("/__test/name")
        .header("Content-Type", "application/json")
        .body(Body::from(body))
        .expect("valid request");
    let test_app = fixture_app().await;
    let response = test_app
        .router
        .clone()
        .oneshot(request)
        .await
        .expect("service response");
    test_app.close().await;
    response
}

async fn get_response(uri: &str) -> Response {
    let request = Request::builder()
        .uri(uri)
        .body(Body::empty())
        .expect("valid request");
    let test_app = fixture_app().await;
    let response = test_app
        .router
        .clone()
        .oneshot(request)
        .await
        .expect("service response");
    test_app.close().await;
    response
}

async fn assert_error(
    response: Response,
    status: StatusCode,
    code: &str,
) -> Value {
    assert_eq!(response.status(), status);
    assert_eq!(response.headers()["content-type"], "application/json");
    let bytes = to_bytes(response.into_body(), 4096)
        .await
        .expect("small error body");
    let body: Value = serde_json::from_slice(&bytes).expect("JSON error");
    assert_eq!(body["error"]["code"], code);
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    body
}

fn body_with_size(size: usize) -> String {
    // Chuỗi ASCII không escape, để tổng số bytes JSON chính xác.
    let overhead = r#"{"name":""}"#.len();
    format!(r#"{{"name":"{}"}}"#, "a".repeat(size - overhead))
}

#[tokio::test]
async fn body_limit_boundary_is_accepted() {
    for size in [MAX_BODY_BYTES - 1, MAX_BODY_BYTES] {
        let response = send_json(body_with_size(size)).await;
        assert_eq!(response.status(), StatusCode::OK, "size: {size}");
    }
}

#[tokio::test]
async fn oversized_body_returns_json_413() {
    let response = send_json(body_with_size(MAX_BODY_BYTES + 1)).await;
    assert_error(response, StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large")
        .await;
}

#[tokio::test]
async fn invalid_paths_return_json_400() {
    for value in ["abc", "0", "-1", "9223372036854775808"] {
        let response = get_response(&format!("/__test/ids/{value}")).await;
        assert_error(response, StatusCode::BAD_REQUEST, "invalid_path").await;
    }
}

#[tokio::test]
async fn valid_path_returns_requested_id() {
    let response = get_response("/__test/ids/42").await;
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1024).await.expect("body");
    assert_eq!(
        serde_json::from_slice::<Value>(&bytes).expect("JSON"),
        json!({"id": 42})
    );
}

#[tokio::test]
async fn invalid_queries_return_json_400() {
    for query in [
        "page=abc",
        "page=-1",
        "page=0",
        "page=1000001",
        "per_page=0",
        "per_page=151",
    ] {
        let response = get_response(&format!("/__test/page?{query}")).await;
        assert_error(response, StatusCode::BAD_REQUEST, "invalid_query").await;
    }
}

#[tokio::test]
async fn query_defaults_and_valid_values_work() {
    for (uri, expected) in [
        ("/__test/page", json!({"page": 1, "per_page": 20})),
        (
            "/__test/page?page=2&per_page=100",
            json!({"page": 2, "per_page": 100}),
        ),
    ] {
        let response = get_response(uri).await;
        assert_eq!(response.status(), StatusCode::OK);
        let bytes = to_bytes(response.into_body(), 1024).await.expect("body");
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).expect("JSON"),
            expected
        );
    }
}

#[tokio::test]
async fn field_validation_includes_fields_map() {
    let response = send_json(r#"{"name":"   "}"#.to_owned()).await;
    let body = assert_error(
        response,
        StatusCode::UNPROCESSABLE_ENTITY,
        "validation_error",
    )
    .await;
    assert_eq!(body["error"]["fields"]["name"], "must not be blank");
}

#[tokio::test]
async fn domain_errors_and_internal_errors_use_envelope() {
    for (uri, status, code) in [
        ("/__test/missing", StatusCode::NOT_FOUND, "not_found"),
        ("/__test/conflict", StatusCode::CONFLICT, "conflict"),
        (
            "/__test/internal",
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
        ),
        (
            "/__test/missing-path",
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
        ),
    ] {
        let body = assert_error(get_response(uri).await, status, code).await;
        assert!(body["error"].get("fields").is_none());
        let rendered = body.to_string();
        for secret in ["SELECT", "secret", "/private", "catalog.db"] {
            assert!(!rendered.contains(secret), "internal detail leaked");
        }
    }
}

#[tokio::test]
async fn database_busy_uses_retryable_503_contract() {
    let response = get_response("/__test/database-busy").await;
    assert_eq!(response.headers()["retry-after"], "1");
    let body = assert_error(
        response,
        StatusCode::SERVICE_UNAVAILABLE,
        "database_busy",
    )
    .await;
    assert_eq!(body["error"]["message"], "Database is busy");
}

#[tokio::test]
async fn fixture_routes_are_not_public_api() {
    let request = Request::builder()
        .uri("/__test/name")
        .body(Body::empty())
        .expect("request");
    let test_app = TestApp::new().await;
    let response = test_app
        .router
        .clone()
        .oneshot(request)
        .await
        .expect("service response");
    assert_error(response, StatusCode::NOT_FOUND, "route_not_found").await;
    test_app.close().await;
}
