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
        &to_bytes(response.into_body(), 32 * 1024)
            .await
            .expect("body"),
    )
    .expect("json")
}
async fn setup(app: &TestApp) -> (i64, i64) {
    let category = request(
        &app.router,
        "POST",
        "/api/v1/categories",
        Some(json!({"name":"Inventory"})),
    )
    .await;
    let category_id = json(category).await["id"].as_i64().unwrap();
    let product = request(&app.router, "POST", "/api/v1/products", Some(json!({"category_id":category_id,"sku":"INV-001","name":"Stock item","price_vnd":10,"status":"active"}))).await;
    let product_id = json(product).await["id"].as_i64().unwrap();
    let warehouse = request(
        &app.router,
        "POST",
        "/api/v1/warehouses",
        Some(json!({"code":"INV-01","name":"Inventory","status":"active"})),
    )
    .await;
    let warehouse_id = json(warehouse).await["id"].as_i64().unwrap();
    (warehouse_id, product_id)
}

#[tokio::test]
async fn adjustment_is_atomic_idempotent_and_never_makes_stock_negative() {
    let app = TestApp::new().await;
    let (warehouse_id, product_id) = setup(&app).await;
    let endpoint =
        format!("/api/v1/warehouses/{warehouse_id}/inventory-adjustments");
    let first = request(
        &app.router,
        "POST",
        &endpoint,
        Some(json!({"product_id":product_id,"delta":10,"idempotency_key":"stock-in-1"})),
    )
    .await;
    assert_eq!(first.status(), StatusCode::CREATED);
    let first = json(first).await;
    let replay = request(
        &app.router,
        "POST",
        &endpoint,
        Some(json!({"product_id":product_id,"delta":10,"idempotency_key":"stock-in-1"})),
    )
    .await;
    assert_eq!(replay.status(), StatusCode::OK);
    assert_eq!(json(replay).await["id"], first["id"]);
    let conflict = request(
        &app.router,
        "POST",
        &endpoint,
        Some(json!({"product_id":product_id,"delta":9,"idempotency_key":"stock-in-1"})),
    )
    .await;
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    assert_eq!(
        json(conflict).await["error"]["code"],
        "idempotency_conflict"
    );
    let outgoing = request(
        &app.router,
        "POST",
        &endpoint,
        Some(json!({"product_id":product_id,"delta":-3,"idempotency_key":"stock-out-1"})),
    )
    .await;
    assert_eq!(outgoing.status(), StatusCode::CREATED);
    let insufficient = request(
        &app.router,
        "POST",
        &endpoint,
        Some(json!({"product_id":product_id,"delta":-8,"idempotency_key":"stock-out-2"})),
    )
    .await;
    assert_eq!(insufficient.status(), StatusCode::CONFLICT);
    assert_eq!(
        json(insufficient).await["error"]["code"],
        "insufficient_stock"
    );

    let concurrent_body = json!({"product_id":product_id,"delta":1,"idempotency_key":"parallel-key"});
    let adjustment_gate = std::sync::Arc::new(tokio::sync::Barrier::new(2));
    let gate_a = adjustment_gate.clone();
    let gate_b = adjustment_gate.clone();
    let body_a = concurrent_body.clone();
    let body_b = concurrent_body;
    let (parallel_a, parallel_b) = tokio::join!(
        async {
            gate_a.wait().await;
            request(&app.router, "POST", &endpoint, Some(body_a)).await
        },
        async {
            gate_b.wait().await;
            request(&app.router, "POST", &endpoint, Some(body_b)).await
        }
    );
    assert!(
        (parallel_a.status() == StatusCode::CREATED
            && parallel_b.status() == StatusCode::OK)
            || (parallel_a.status() == StatusCode::OK
                && parallel_b.status() == StatusCode::CREATED)
    );
    assert_eq!(json(parallel_a).await["id"], json(parallel_b).await["id"]);
    let overflow = request(
        &app.router,
        "POST",
        &endpoint,
        Some(json!({"product_id":product_id,"delta":i64::MAX,"idempotency_key":"overflow"})),
    )
    .await;
    assert_eq!(overflow.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let other = request(
        &app.router,
        "POST",
        "/api/v1/warehouses",
        Some(
            json!({"code":"INV-02","name":"Other inventory","status":"active"}),
        ),
    )
    .await;
    assert_eq!(other.status(), StatusCode::CREATED);
    let other_id = json(other).await["id"].as_i64().unwrap();
    let separate_stock = request(
        &app.router,
        "POST",
        &format!("/api/v1/warehouses/{other_id}/inventory-adjustments"),
        Some(json!({"product_id":product_id,"delta":2,"idempotency_key":"separate-warehouse"})),
    )
    .await;
    assert_eq!(separate_stock.status(), StatusCode::CREATED);

    sqlx::query("CREATE TRIGGER fail_inventory_movement BEFORE INSERT ON inventory_movements BEGIN SELECT RAISE(ABORT, 'test injected failure'); END")
        .execute(&app.pool).await.expect("fault injection trigger");
    let failed = request(
        &app.router,
        "POST",
        &endpoint,
        Some(json!({"product_id":product_id,"delta":5,"idempotency_key":"rollback-check"})),
    )
    .await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let quantity: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id = ? AND product_id = ?",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .expect("balance remains");
    assert_eq!(quantity, 8);
    let ledger_total: i64 = sqlx::query_scalar(
        "SELECT SUM(delta) FROM inventory_movements WHERE warehouse_id = ? AND product_id = ?",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .expect("ledger total");
    assert_eq!(quantity, ledger_total);
    let movements: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory_movements WHERE warehouse_id = ?",
    )
    .bind(warehouse_id)
    .fetch_one(&app.pool)
    .await
    .expect("ledger count");
    assert_eq!(movements, 3);
    sqlx::query("DROP TRIGGER fail_inventory_movement")
        .execute(&app.pool)
        .await
        .expect("remove trigger");

    sqlx::query("UPDATE warehouses SET status = 'inactive' WHERE id = ?")
        .bind(warehouse_id)
        .execute(&app.pool)
        .await
        .expect("deactivate warehouse");
    let replay_inactive = request(
        &app.router,
        "POST",
        &endpoint,
        Some(json!({"product_id":product_id,"delta":10,"idempotency_key":"stock-in-1"})),
    )
    .await;
    assert_eq!(replay_inactive.status(), StatusCode::OK);
    let list = request(
        &app.router,
        "GET",
        &format!("/api/v1/warehouses/{warehouse_id}/inventory"),
        None,
    )
    .await;
    assert_eq!(list.status(), StatusCode::OK);
    assert_eq!(json(list).await["data"][0]["quantity"], 8);
    app.close().await;
}
