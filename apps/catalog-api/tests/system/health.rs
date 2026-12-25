use crate::common::TestApp;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

#[tokio::test]
async fn health_returns_ok() {
    // Arrange: HTTP request trong RAM, không mở cổng TCP.
    let request = Request::builder()
        .method("GET")
        .uri("/health")
        .body(Body::empty())
        .expect("request phải hợp lệ");
    let test_app = TestApp::new().await;
    // Act: oneshot đưa một request qua Router thật.
    let response = test_app
        .router
        .clone()
        .oneshot(request)
        .await
        .expect("router service không được lỗi");

    // Assert status trước; router rỗng sẽ trả 404, khiến test RED đúng lý do.
    assert_eq!(response.status(), StatusCode::OK);

    // Chỉ body nhỏ của health; giới hạn đọc trong test để tránh body không mong đợi quá lớn.
    let bytes = to_bytes(response.into_body(), 1024)
        .await
        .expect("đọc được body");
    let body: Value =
        serde_json::from_slice(&bytes).expect("body phải là JSON");
    assert_eq!(body, json!({"status": "ok"}));
    test_app.close().await;
}
