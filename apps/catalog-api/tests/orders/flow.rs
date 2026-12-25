use crate::common::TestApp;
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn call(
    router: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = if let Some(value) = body {
        builder = builder.header("content-type", "application/json");
        Body::from(value.to_string())
    } else {
        Body::empty()
    };
    let response: Response = router
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 32 * 1024).await.unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, body)
}

#[tokio::test]
async fn complete_catalog_inventory_order_flow_keeps_ledger_consistent() {
    let app = TestApp::new().await;
    let (status, category) = call(
        &app.router,
        "POST",
        "/api/v1/categories",
        Some(json!({"name":"Flow category"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, brand) = call(
        &app.router,
        "POST",
        "/api/v1/brands",
        Some(json!({"name":"Flow brand"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, tag) = call(
        &app.router,
        "POST",
        "/api/v1/tags",
        Some(json!({"name":"flow-tag"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, product) = call(&app.router, "POST", "/api/v1/products", Some(json!({"category_id":category["id"],"brand_id":brand["id"],"sku":"FLOW-001","name":"Flow product","price_vnd":500,"status":"active"}))).await;
    assert_eq!(status, StatusCode::CREATED);
    let product_id = product["id"].as_i64().unwrap();
    let (status, tags) = call(
        &app.router,
        "PUT",
        &format!("/api/v1/products/{product_id}/tags"),
        Some(json!({"tag_ids":[tag["id"]]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tags[0]["name"], "flow-tag");
    let (status, customer) = call(
        &app.router,
        "POST",
        "/api/v1/customers",
        Some(json!({"email":"flow@example.test","full_name":"Flow buyer","status":"active"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let customer_id = customer["id"].as_i64().unwrap();
    let (status, address) = call(&app.router, "POST", &format!("/api/v1/customers/{customer_id}/addresses"), Some(json!({"recipient_name":"Flow buyer","phone":"0900000012","address_line":"12 Flow Road","city":"Hanoi"}))).await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, warehouse) = call(
        &app.router,
        "POST",
        "/api/v1/warehouses",
        Some(
            json!({"code":"FLOW-1","name":"Flow warehouse","status":"active"}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let warehouse_id = warehouse["id"].as_i64().unwrap();
    let (status, _) = call(
        &app.router,
        "POST",
        &format!("/api/v1/warehouses/{warehouse_id}/inventory-adjustments"),
        Some(json!({"product_id":product_id,"delta":4,"idempotency_key":"flow-stock"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, order) = call(&app.router, "POST", "/api/v1/orders", Some(json!({"customer_id":customer_id,"warehouse_id":warehouse_id,"address_id":address["id"],"items":[{"product_id":product_id,"quantity":2}]}))).await;
    assert_eq!(status, StatusCode::CREATED);
    let order_id = order["id"].as_i64().unwrap();
    let (status, _) = call(
        &app.router,
        "DELETE",
        &format!("/api/v1/products/{product_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = call(
        &app.router,
        "DELETE",
        &format!("/api/v1/customers/{customer_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = call(
        &app.router,
        "DELETE",
        &format!("/api/v1/warehouses/{warehouse_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = call(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{order_id}/confirm"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(
        &app.router,
        "POST",
        &format!("/api/v1/warehouses/{warehouse_id}/inventory-adjustments"),
        Some(
            json!({"product_id":product_id,"delta":i64::MAX - 2,"idempotency_key":"capacity-fill"}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = call(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{order_id}/cancel"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let state: String =
        sqlx::query_scalar("SELECT status FROM orders WHERE id=?")
            .bind(order_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(state, "confirmed");
    let (status, _) = call(
        &app.router,
        "POST",
        &format!("/api/v1/warehouses/{warehouse_id}/inventory-adjustments"),
        Some(json!({"product_id":product_id,"delta":-2,"idempotency_key":"capacity-room"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = call(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{order_id}/cancel"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let balance: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id=? AND product_id=?",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let ledger_total: i64 = sqlx::query_scalar(
        "SELECT SUM(delta) FROM inventory_movements WHERE warehouse_id=? AND product_id=?",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(balance, i64::MAX);
    assert_eq!(balance, ledger_total);
    app.close().await;
}
