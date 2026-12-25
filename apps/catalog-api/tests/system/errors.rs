use crate::common::TestApp;
use axum::{
    Json,
    body::{Body, to_bytes},
    extract::rejection::JsonRejection,
    http::{Request, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use catalog_api::json_rejection_response;
use serde::Deserialize;
use serde_json::Value;
use tower::ServiceExt;

#[tokio::test]
async fn unknown_route_returns_json_error() {
    // Arrange: tạo request tới đường dẫn không được đăng ký.
    let request = Request::builder()
        .method("GET")
        .uri("/not-found")
        .body(Body::empty())
        .expect("request phải hợp lệ");

    // Act: gửi request qua router thật trong RAM, không cần mở server.
    let test_app = TestApp::new().await;
    let response = test_app
        .router
        .clone()
        .oneshot(request)
        .await
        .expect("router service không được lỗi");

    // Assert: đường dẫn không tồn tại phải trả HTTP 404.
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Đọc body với giới hạn 1024 bytes để tránh đọc dữ liệu quá lớn.
    let bytes = to_bytes(response.into_body(), 1024)
        .await
        .expect("đọc được response body");

    // Body lỗi cũng phải là JSON, không phải text hoặc body rỗng.
    let body: Value =
        serde_json::from_slice(&bytes).expect("error body phải là JSON");

    // Error code cố định để client có thể xử lý bằng chương trình.
    assert_eq!(body["error"]["code"], "route_not_found");

    // Message phục vụ người đọc: phải là chuỗi không rỗng.
    // Không ép đúng câu chữ vì contract không cố định nội dung message.
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty()),
        "error.message phải là chuỗi không rỗng"
    );
    test_app.close().await;
}

#[tokio::test]
async fn unsupported_method_returns_json_error() {
    // /health tồn tại nhưng chỉ hỗ trợ GET, không phải POST.
    let request = Request::builder()
        .method("POST")
        .uri("/health")
        .body(Body::empty())
        .expect("request phải hợp lệ");
    let test_app = TestApp::new().await;
    let response = test_app
        .router
        .clone()
        .oneshot(request)
        .await
        .expect("router service không được lỗi");

    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);

    let bytes = to_bytes(response.into_body(), 1024)
        .await
        .expect("đọc được response body");

    let body: Value =
        serde_json::from_slice(&bytes).expect("error body phải là JSON");

    assert_eq!(body["error"]["code"], "method_not_allowed");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    test_app.close().await;
}

#[tokio::test]
async fn malformed_json_returns_uniform_error() {
    // Chỉ router của test này có endpoint /__test/json.
    let test_app = TestApp::new().await;
    let router = test_app
        .router
        .clone()
        .route("/__test/json", post(accept_json));

    // Content-Type đúng nhưng JSON thiếu phần giá trị và dấu đóng }.
    let request = Request::builder()
        .method("POST")
        .uri("/__test/json")
        .header("Content-Type", "application/json")
        .body(Body::from(r#"{"name": "#))
        .expect("request phải hợp lệ");

    let response = router
        .oneshot(request)
        .await
        .expect("router service không được lỗi");

    // Sai cú pháp JSON phải trả HTTP 400.
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);

    let bytes = to_bytes(response.into_body(), 1024)
        .await
        .expect("đọc được response body");

    // Lỗi cũng phải dùng JSON envelope chung của project.
    let body: Value =
        serde_json::from_slice(&bytes).expect("error body phải là JSON");

    assert_eq!(body["error"]["code"], "invalid_json");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    test_app.close().await;
}

#[tokio::test]
async fn missing_content_type_returns_uniform_error() {
    let test_app = TestApp::new().await;
    let router = test_app
        .router
        .clone()
        .route("/__test/json", post(accept_json));

    // JSON hợp lệ nhưng cố ý không gửi Content-Type.
    let request = Request::builder()
        .method("POST")
        .uri("/__test/json")
        .body(Body::from(r#"{"name":"Rust"}"#))
        .expect("request phải hợp lệ");

    let response = router
        .oneshot(request)
        .await
        .expect("router service không được lỗi");

    assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    let bytes = to_bytes(response.into_body(), 1024)
        .await
        .expect("đọc được response body");

    let body: Value =
        serde_json::from_slice(&bytes).expect("error body phải là JSON");

    assert_eq!(body["error"]["code"], "unsupported_media_type");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    test_app.close().await;
}

#[tokio::test]
async fn wrong_content_type_returns_uniform_error() {
    let test_app = TestApp::new().await;
    let router = test_app
        .router
        .clone()
        .route("/__test/json", post(accept_json));

    // JSON hợp lệ nhưng cố ý gửi Content-Type không phù hợp.
    let request = Request::builder()
        .method("POST")
        .uri("/__test/json")
        .header("Content-Type", "text/plain")
        .body(Body::from(r#"{"name":"Rust"}"#))
        .expect("request phải hợp lệ");

    let response = router
        .oneshot(request)
        .await
        .expect("router service không được lỗi");

    assert_eq!(response.status(), StatusCode::UNSUPPORTED_MEDIA_TYPE);

    let bytes = to_bytes(response.into_body(), 1024)
        .await
        .expect("đọc được response body");

    let body: Value =
        serde_json::from_slice(&bytes).expect("error body phải là JSON");

    assert_eq!(body["error"]["code"], "unsupported_media_type");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    test_app.close().await;
}

async fn accept_json(result: Result<Json<Value>, JsonRejection>) -> Response {
    match result {
        // Parse thành công: trả lại JSON nhận được.
        Ok(Json(payload)) => Json(payload).into_response(),

        // Parse thất bại: dùng mapper thật trong library.
        Err(rejection) => json_rejection_response(rejection),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NameInput {
    name: String,
}

async fn accept_name(
    result: Result<Json<NameInput>, JsonRejection>,
) -> Response {
    match result {
        // Deserialize thành công: trả lại name nhận được.
        Ok(Json(payload)) => {
            Json(serde_json::json!({"name": payload.name})).into_response()
        }

        // Dùng mapper thật trong library, không dựng lỗi riêng trong test.
        Err(rejection) => json_rejection_response(rejection),
    }
}

#[tokio::test]
async fn wrong_field_type_returns_validation_error() {
    let test_app = TestApp::new().await;
    let router = test_app
        .router
        .clone()
        .route("/__test/name", post(accept_name));

    // JSON hợp lệ nhưng name là số, không phải chuỗi.
    let request = Request::builder()
        .method("POST")
        .uri("/__test/name")
        .header("Content-Type", "application/json")
        .body(Body::from(r#"{"name":123}"#))
        .expect("request phải hợp lệ");

    let response = router
        .oneshot(request)
        .await
        .expect("router service không được lỗi");

    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let bytes = to_bytes(response.into_body(), 1024)
        .await
        .expect("đọc được response body");

    let body: Value =
        serde_json::from_slice(&bytes).expect("error body phải là JSON");

    assert_eq!(body["error"]["code"], "validation_error");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    test_app.close().await;
}

#[tokio::test]
async fn missing_field_returns_validation_error() {
    let test_app = TestApp::new().await;
    let router = test_app
        .router
        .clone()
        .route("/__test/name", post(accept_name));

    // JSON hợp lệ nhưng thiếu field name bắt buộc.
    let request = Request::builder()
        .method("POST")
        .uri("/__test/name")
        .header("Content-Type", "application/json")
        .body(Body::from("{}"))
        .expect("request phải hợp lệ");

    let response = router
        .oneshot(request)
        .await
        .expect("router service không được lỗi");

    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let bytes = to_bytes(response.into_body(), 1024)
        .await
        .expect("đọc được response body");

    let body: Value =
        serde_json::from_slice(&bytes).expect("error body phải là JSON");

    assert_eq!(body["error"]["code"], "validation_error");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    test_app.close().await;
}

#[tokio::test]
async fn unknown_field_returns_validation_error() {
    let test_app = TestApp::new().await;
    let router = test_app
        .router
        .clone()
        .route("/__test/name", post(accept_name));
    // JSON hợp lệ nhưng có field extra không thuộc DTO.
    let request = Request::builder()
        .method("POST")
        .uri("/__test/name")
        .header("Content-Type", "application/json")
        .body(Body::from(r#"{"name":"Rust","extra":true}"#))
        .expect("request phải hợp lệ");

    let response = router
        .oneshot(request)
        .await
        .expect("router service không được lỗi");

    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let bytes = to_bytes(response.into_body(), 1024)
        .await
        .expect("đọc được response body");

    let body: Value =
        serde_json::from_slice(&bytes).expect("error body phải là JSON");

    assert_eq!(body["error"]["code"], "validation_error");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|message| !message.is_empty())
    );
    test_app.close().await;
}
