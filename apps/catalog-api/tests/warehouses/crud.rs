use crate::common::TestApp;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn request(
    router: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> Response {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = if let Some(value) = body {
        builder = builder.header("content-type", "application/json");
        Body::from(value.to_string())
    } else {
        Body::empty()
    };
    router
        .clone()
        .oneshot(builder.body(body).expect("request"))
        .await
        .expect("response")
}
async fn json(response: Response) -> Value {
    serde_json::from_slice(
        &to_bytes(response.into_body(), 16 * 1024)
            .await
            .expect("body"),
    )
    .expect("json")
}

#[tokio::test]
async fn warehouse_crud_normalizes_and_enforces_unique_code() {
    let app = TestApp::new().await;
    let created = request(
        &app.router,
        "POST",
        "/api/v1/warehouses",
        Some(json!({"code":" hcm-01 ","name":"  Ho Chi Minh  ","status":"active"})),
    )
    .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = json(created).await;
    assert_eq!(created["code"], "HCM-01");
    assert_eq!(created["name"], "Ho Chi Minh");
    let duplicate = request(
        &app.router,
        "POST",
        "/api/v1/warehouses",
        Some(json!({"code":"HCM-01","name":"Duplicate","status":"active"})),
    )
    .await;
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);
    let id = created["id"].as_i64().unwrap();
    let updated = request(
        &app.router,
        "PUT",
        &format!("/api/v1/warehouses/{id}"),
        Some(json!({"code":"HAN-01","name":"Hanoi","status":"inactive"})),
    )
    .await;
    assert_eq!(updated.status(), StatusCode::OK);
    assert_eq!(json(updated).await["status"], "inactive");
    let active_warehouse = request(
        &app.router,
        "POST",
        "/api/v1/warehouses",
        Some(json!({"code":"ACTIVE-01","name":"Active Warehouse","status":"active"})),
    )
    .await;
    assert_eq!(active_warehouse.status(), StatusCode::CREATED);
    let read = request(
        &app.router,
        "GET",
        &format!("/api/v1/warehouses/{id}"),
        None,
    )
    .await;
    assert_eq!(read.status(), StatusCode::OK);
    let list = request(&app.router, "GET", "/api/v1/warehouses", None).await;
    assert_eq!(list.status(), StatusCode::OK);
    assert_eq!(json(list).await["data"].as_array().unwrap().len(), 2);
    let active_warehouses = request(
        &app.router,
        "GET",
        "/api/v1/warehouses?status=active&page=1&per_page=10",
        None,
    )
    .await;
    let active_warehouses = json(active_warehouses).await;
    assert_eq!(active_warehouses["pagination"]["total"], 1);
    assert_eq!(active_warehouses["data"][0]["status"], "active");
    let deleted = request(
        &app.router,
        "DELETE",
        &format!("/api/v1/warehouses/{id}"),
        None,
    )
    .await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    app.close().await;
}
