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

#[tokio::test]
async fn draft_order_snapshots_sources_and_rolls_back_all_items_on_failure() {
    let app = TestApp::new().await;
    let category = json(
        request(
            &app.router,
            "POST",
            "/api/v1/categories",
            Some(json!({"name":"Order products"})),
        )
        .await,
    )
    .await;
    let category_id = category["id"].as_i64().unwrap();
    let make_product = |sku: &str, name: &str, price: i64| json!({"category_id":category_id,"sku":sku,"name":name,"price_vnd":price,"status":"active"});
    let first = json(
        request(
            &app.router,
            "POST",
            "/api/v1/products",
            Some(make_product("ORD-001", "First", 100)),
        )
        .await,
    )
    .await;
    let second = json(
        request(
            &app.router,
            "POST",
            "/api/v1/products",
            Some(make_product("ORD-002", "Second", 250)),
        )
        .await,
    )
    .await;
    let customer = json(
        request(
            &app.router,
            "POST",
            "/api/v1/customers",
            Some(json!({"email":"buyer@example.test","full_name":"Buyer","status":"active"})),
        )
        .await,
    )
    .await;
    let customer_id = customer["id"].as_i64().unwrap();
    let address = json(request(&app.router, "POST", &format!("/api/v1/customers/{customer_id}/addresses"), Some(json!({"recipient_name":"Buyer","phone":"0900000000","address_line":"1 Road","city":"Hanoi"}))).await).await;
    let warehouse = json(
        request(
            &app.router,
            "POST",
            "/api/v1/warehouses",
            Some(json!({"code":"ORD-01","name":"Order warehouse","status":"active"})),
        )
        .await,
    )
    .await;
    let warehouse_id = warehouse["id"].as_i64().unwrap();
    let payload = json!({"customer_id":customer_id,"warehouse_id":warehouse_id,"address_id":address["id"],"items":[{"product_id":first["id"],"quantity":2},{"product_id":second["id"],"quantity":1}]});
    let created =
        request(&app.router, "POST", "/api/v1/orders", Some(payload.clone()))
            .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = json(created).await;
    assert_eq!(created["status"], "draft");
    assert_eq!(created["total_vnd"], 450);
    assert_eq!(created["items"][0]["sku_snapshot"], "ORD-001");
    let order_id = created["id"].as_i64().unwrap();
    assert_eq!(created["customer_name_snapshot"], customer["full_name"]);
    sqlx::query("UPDATE customers SET full_name='Renamed customer' WHERE id=?")
        .bind(customer_id)
        .execute(&app.pool)
        .await
        .unwrap();
    let reread = json(
        request(
            &app.router,
            "GET",
            &format!("/api/v1/orders/{order_id}"),
            None,
        )
        .await,
    )
    .await;
    assert_eq!(reread["customer_name_snapshot"], customer["full_name"]);

    sqlx::query("UPDATE customers SET status='inactive' WHERE id=?")
        .bind(customer_id)
        .execute(&app.pool)
        .await
        .unwrap();
    let inactive_customer_create =
        request(&app.router, "POST", "/api/v1/orders", Some(payload.clone()))
            .await;
    assert_eq!(
        inactive_customer_create.status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    sqlx::query("UPDATE customers SET status='active' WHERE id=?")
        .bind(customer_id)
        .execute(&app.pool)
        .await
        .unwrap();
    for bad_items in [
        json!([{"product_id":first["id"],"quantity":0}]),
        json!([{"product_id":first["id"],"quantity":10001}]),
    ] {
        let invalid = request(&app.router, "POST", "/api/v1/orders", Some(json!({"customer_id":customer_id,"warehouse_id":warehouse_id,"address_id":address["id"],"items":bad_items}))).await;
        assert_eq!(invalid.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
    sqlx::query("UPDATE warehouses SET status='inactive' WHERE id=?")
        .bind(warehouse_id)
        .execute(&app.pool)
        .await
        .unwrap();
    let inactive_warehouse = request(&app.router, "POST", "/api/v1/orders", Some(json!({"customer_id":customer_id,"warehouse_id":warehouse_id,"address_id":address["id"],"items":[{"product_id":first["id"],"quantity":1}]}))).await;
    assert_eq!(
        inactive_warehouse.status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    sqlx::query("UPDATE warehouses SET status='active' WHERE id=?")
        .bind(warehouse_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE products SET status='inactive' WHERE id=?")
        .bind(second["id"].as_i64().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    let inactive_product = request(&app.router, "POST", "/api/v1/orders", Some(json!({"customer_id":customer_id,"warehouse_id":warehouse_id,"address_id":address["id"],"items":[{"product_id":second["id"],"quantity":1}]}))).await;
    assert_eq!(inactive_product.status(), StatusCode::UNPROCESSABLE_ENTITY);
    sqlx::query("UPDATE products SET status='active' WHERE id=?")
        .bind(second["id"].as_i64().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    let expensive = json(request(&app.router, "POST", "/api/v1/products", Some(json!({"category_id":category_id,"sku":"OVER-001","name":"Overflow price","price_vnd":i64::MAX,"status":"active"}))).await).await;
    let overflow = request(&app.router, "POST", "/api/v1/orders", Some(json!({"customer_id":customer_id,"warehouse_id":warehouse_id,"address_id":address["id"],"items":[{"product_id":expensive["id"],"quantity":2}]}))).await;
    assert_eq!(overflow.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let inventory_endpoint =
        format!("/api/v1/warehouses/{warehouse_id}/inventory-adjustments");
    for (id, delta, key) in [
        (first["id"].as_i64().unwrap(), 5, "initial-1"),
        (second["id"].as_i64().unwrap(), 5, "initial-2"),
    ] {
        let response = request(
            &app.router,
            "POST",
            &inventory_endpoint,
            Some(json!({"product_id":id,"delta":delta,"idempotency_key":key})),
        )
        .await;
        assert_eq!(
            response.status(),
            StatusCode::CREATED,
            "{}",
            json(response).await
        );
    }
    let overdraw = request(&app.router, "POST", "/api/v1/orders", Some(json!({"customer_id":customer_id,"warehouse_id":warehouse_id,"address_id":address["id"],"items":[{"product_id":first["id"],"quantity":1},{"product_id":second["id"],"quantity":6}]}))).await;
    assert_eq!(overdraw.status(), StatusCode::CREATED);
    let overdraw_id = json(overdraw).await["id"].as_i64().unwrap();
    let denied = request(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{overdraw_id}/confirm"),
        Some(json!({})),
    )
    .await;
    assert_eq!(denied.status(), StatusCode::CONFLICT);
    assert_eq!(json(denied).await["error"]["code"], "insufficient_stock");
    let draft_cancel = request(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{overdraw_id}/cancel"),
        Some(json!({})),
    )
    .await;
    assert_eq!(draft_cancel.status(), StatusCode::OK);
    assert_eq!(json(draft_cancel).await["status"], "cancelled");
    let invalid_reconfirm = request(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{overdraw_id}/confirm"),
        Some(json!({})),
    )
    .await;
    assert_eq!(invalid_reconfirm.status(), StatusCode::CONFLICT);
    let first_quantity: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id=? AND product_id=?",
    )
    .bind(warehouse_id)
    .bind(first["id"].as_i64().unwrap())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(first_quantity, 5);
    let overdraw_state: String =
        sqlx::query_scalar("SELECT status FROM orders WHERE id=?")
            .bind(overdraw_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(overdraw_state, "cancelled");

    // An accepted draft keeps its source snapshots even if linked records are
    // later deactivated; confirmation still requires sufficient inventory.
    sqlx::query("UPDATE customers SET status='inactive' WHERE id=?")
        .bind(customer_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE warehouses SET status='inactive' WHERE id=?")
        .bind(warehouse_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE products SET status='inactive' WHERE id=?")
        .bind(second["id"].as_i64().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    let untouched_stock: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id=? AND product_id=?",
    )
    .bind(warehouse_id)
    .bind(first["id"].as_i64().unwrap())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(untouched_stock, 5);

    let confirmed = request(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{order_id}/confirm"),
        Some(json!({})),
    )
    .await;
    assert_eq!(confirmed.status(), StatusCode::OK);
    assert_eq!(json(confirmed).await["status"], "confirmed");
    let confirmed_stock: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id=? AND product_id=?",
    )
    .bind(warehouse_id)
    .bind(first["id"].as_i64().unwrap())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(confirmed_stock, 3);
    sqlx::query("UPDATE customers SET status='active' WHERE id=?")
        .bind(customer_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE warehouses SET status='active' WHERE id=?")
        .bind(warehouse_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE products SET status='active' WHERE id=?")
        .bind(second["id"].as_i64().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE products SET status='inactive' WHERE id=?")
        .bind(first["id"].as_i64().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    let confirm_uri = format!("/api/v1/orders/{order_id}/confirm");
    let confirm_gate = std::sync::Arc::new(tokio::sync::Barrier::new(2));
    let gate_a = confirm_gate.clone();
    let gate_b = confirm_gate.clone();
    let (confirm_a, confirm_b) = tokio::join!(
        async {
            gate_a.wait().await;
            request(&app.router, "POST", &confirm_uri, Some(json!({}))).await
        },
        async {
            gate_b.wait().await;
            request(&app.router, "POST", &confirm_uri, Some(json!({}))).await
        }
    );
    assert_eq!(confirm_a.status(), StatusCode::OK);
    assert_eq!(confirm_b.status(), StatusCode::OK);
    sqlx::query("UPDATE products SET status='active' WHERE id=?")
        .bind(first["id"].as_i64().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    let after_confirm_movements: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory_movements WHERE order_id=?",
    )
    .bind(order_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(after_confirm_movements, 2);
    sqlx::query("UPDATE customers SET status='inactive' WHERE id=?")
        .bind(customer_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE warehouses SET status='inactive' WHERE id=?")
        .bind(warehouse_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE products SET status='inactive' WHERE id=?")
        .bind(first["id"].as_i64().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    let cancel_uri = format!("/api/v1/orders/{order_id}/cancel");
    let cancel_gate = std::sync::Arc::new(tokio::sync::Barrier::new(2));
    let gate_a = cancel_gate.clone();
    let gate_b = cancel_gate.clone();
    let (cancel_a, cancel_b) = tokio::join!(
        async {
            gate_a.wait().await;
            request(&app.router, "POST", &cancel_uri, Some(json!({}))).await
        },
        async {
            gate_b.wait().await;
            request(&app.router, "POST", &cancel_uri, Some(json!({}))).await
        }
    );
    assert_eq!(cancel_a.status(), StatusCode::OK);
    assert_eq!(cancel_b.status(), StatusCode::OK);
    sqlx::query("UPDATE customers SET status='active' WHERE id=?")
        .bind(customer_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE warehouses SET status='active' WHERE id=?")
        .bind(warehouse_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE products SET status='active' WHERE id=?")
        .bind(first["id"].as_i64().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    let confirm_cancelled = request(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{order_id}/confirm"),
        Some(json!({})),
    )
    .await;
    assert_eq!(confirm_cancelled.status(), StatusCode::CONFLICT);
    let final_quantity: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id=? AND product_id=?",
    )
    .bind(warehouse_id)
    .bind(first["id"].as_i64().unwrap())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(final_quantity, 5);

    let edited = request(
        &app.router,
        "PUT",
        &format!("/api/v1/products/{}", first["id"]),
        Some(make_product("ORD-001", "Renamed", 999)),
    )
    .await;
    assert_eq!(edited.status(), StatusCode::OK);
    let fetched = json(
        request(
            &app.router,
            "GET",
            &format!("/api/v1/orders/{order_id}"),
            None,
        )
        .await,
    )
    .await;
    assert_eq!(fetched["items"][0]["name_snapshot"], "First");
    assert_eq!(fetched["items"][0]["unit_price_vnd"], 100);
    assert_eq!(fetched["total_vnd"], 450);
    let address_edit = request(&app.router, "PUT", &format!("/api/v1/customers/{customer_id}/addresses/{}", address["id"]), Some(json!({
        "recipient_name":"Buyer", "phone":"0900000000", "address_line":"Changed Road", "city":"Saigon"
    }))).await;
    assert_eq!(address_edit.status(), StatusCode::OK);
    let after_address_edit = json(
        request(
            &app.router,
            "GET",
            &format!("/api/v1/orders/{order_id}"),
            None,
        )
        .await,
    )
    .await;
    assert_eq!(after_address_edit["address_line"], "1 Road");
    let list = json(
        request(
            &app.router,
            "GET",
            &format!(
                "/api/v1/orders?customer_id={customer_id}&status=cancelled"
            ),
            None,
        )
        .await,
    )
    .await;
    assert_eq!(list["pagination"]["total"], 2);

    let other_customer = json(
        request(
            &app.router,
            "POST",
            "/api/v1/customers",
            Some(json!({"email":"other-order@example.test","full_name":"Other","status":"active"})),
        )
        .await,
    )
    .await;
    let wrong_owner = request(&app.router, "POST", "/api/v1/orders", Some(json!({"customer_id":other_customer["id"],"warehouse_id":warehouse_id,"address_id":address["id"],"items":[{"product_id":first["id"],"quantity":1}]}))).await;
    assert_eq!(wrong_owner.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let duplicate_items = json!({"customer_id":customer_id,"warehouse_id":warehouse_id,"address_id":address["id"],"items":[{"product_id":first["id"],"quantity":1},{"product_id":first["id"],"quantity":1}]});
    let duplicate =
        request(&app.router, "POST", "/api/v1/orders", Some(duplicate_items))
            .await;
    assert_eq!(duplicate.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let items_before: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM order_items")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let trigger = format!(
        "CREATE TRIGGER fail_order_item BEFORE INSERT ON order_items WHEN NEW.product_id = {} BEGIN SELECT RAISE(ABORT, 'injected item error'); END",
        second["id"].as_i64().unwrap()
    );
    sqlx::query(sqlx::AssertSqlSafe(trigger))
        .execute(&app.pool)
        .await
        .unwrap();
    let failed =
        request(&app.router, "POST", "/api/v1/orders", Some(payload)).await;
    assert_eq!(failed.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(before, after);
    let items_after: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM order_items")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(items_before, items_after);
    app.close().await;
}

#[tokio::test]
async fn concurrent_orders_cannot_sell_the_last_unit_twice() {
    let app = TestApp::new().await;
    let category_id: i64 = sqlx::query_scalar(
        "INSERT INTO categories(name) VALUES ('Concurrency') RETURNING id",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let product_id: i64 = sqlx::query_scalar("INSERT INTO products(category_id, sku, name, price_vnd, status) VALUES (?, 'RACE-001', 'Last unit', 100, 'active') RETURNING id")
        .bind(category_id).fetch_one(&app.pool).await.unwrap();
    let warehouse_id: i64 = sqlx::query_scalar("INSERT INTO warehouses(code, name, status) VALUES ('RACE-1', 'Race warehouse', 'active') RETURNING id")
        .fetch_one(&app.pool).await.unwrap();
    let customer_id: i64 = sqlx::query_scalar("INSERT INTO customers(email, full_name, status) VALUES ('race@example.test', 'Race buyer', 'active') RETURNING id")
        .fetch_one(&app.pool).await.unwrap();
    let address_id: i64 = sqlx::query_scalar("INSERT INTO customer_addresses(customer_id, recipient_name, phone, address_line, city) VALUES (?, 'Race buyer', '0900000000', '1 Road', 'Hanoi') RETURNING id")
        .bind(customer_id).fetch_one(&app.pool).await.unwrap();
    sqlx::query(
        "INSERT INTO inventory_balances(warehouse_id, product_id, quantity) VALUES (?, ?, 1)",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO inventory_movements(warehouse_id, product_id, kind, delta, idempotency_key) VALUES (?, ?, 'adjustment', 1, 'race-stock')")
        .bind(warehouse_id).bind(product_id).execute(&app.pool).await.unwrap();
    let create = json!({"customer_id":customer_id,"warehouse_id":warehouse_id,"address_id":address_id,"items":[{"product_id":product_id,"quantity":1}]});
    let first = json(
        request(&app.router, "POST", "/api/v1/orders", Some(create.clone()))
            .await,
    )
    .await["id"]
        .as_i64()
        .unwrap();
    let second = json(
        request(&app.router, "POST", "/api/v1/orders", Some(create)).await,
    )
    .await["id"]
        .as_i64()
        .unwrap();
    let recent = json(
        request(
            &app.router,
            "GET",
            "/api/v1/orders?page=1&per_page=10",
            None,
        )
        .await,
    )
    .await;
    assert_eq!(recent["data"][0]["id"], second);
    assert_eq!(recent["data"][1]["id"], first);
    let uri_a = format!("/api/v1/orders/{first}/confirm");
    let uri_b = format!("/api/v1/orders/{second}/confirm");
    let confirm_gate = std::sync::Arc::new(tokio::sync::Barrier::new(2));
    let gate_a = confirm_gate.clone();
    let gate_b = confirm_gate.clone();
    let (result_a, result_b) = tokio::join!(
        async {
            gate_a.wait().await;
            request(&app.router, "POST", &uri_a, Some(json!({}))).await
        },
        async {
            gate_b.wait().await;
            request(&app.router, "POST", &uri_b, Some(json!({}))).await
        }
    );
    assert!([result_a.status(), result_b.status()].contains(&StatusCode::OK));
    assert!(
        [result_a.status(), result_b.status()].contains(&StatusCode::CONFLICT)
    );
    let confirmed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM orders WHERE status = 'confirmed'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let remaining: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id = ? AND product_id = ?",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let confirmations: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory_movements WHERE kind = 'order_confirm'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!((confirmed, remaining, confirmations), (1, 0, 1));
    app.close().await;
}

#[tokio::test]
async fn concurrent_confirm_and_cancel_leave_a_serializable_final_state() {
    let app = TestApp::new().await;
    let category_id: i64 = sqlx::query_scalar(
        "INSERT INTO categories(name) VALUES ('State race') RETURNING id",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let product_id: i64 = sqlx::query_scalar("INSERT INTO products(category_id, sku, name, price_vnd, status) VALUES (?, 'STATE-001', 'Racing item', 1, 'active') RETURNING id").bind(category_id).fetch_one(&app.pool).await.unwrap();
    let warehouse_id: i64 = sqlx::query_scalar("INSERT INTO warehouses(code, name, status) VALUES ('STATE-1', 'State warehouse', 'active') RETURNING id").fetch_one(&app.pool).await.unwrap();
    let customer_id: i64 = sqlx::query_scalar("INSERT INTO customers(email, full_name, status) VALUES ('state@example.test', 'State user', 'active') RETURNING id").fetch_one(&app.pool).await.unwrap();
    let address_id: i64 = sqlx::query_scalar("INSERT INTO customer_addresses(customer_id, recipient_name, phone, address_line, city) VALUES (?, 'State user', '0900000000', '1 Road', 'Hanoi') RETURNING id").bind(customer_id).fetch_one(&app.pool).await.unwrap();
    sqlx::query(
        "INSERT INTO inventory_balances(warehouse_id, product_id, quantity) VALUES (?, ?, 1)",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO inventory_movements(warehouse_id, product_id, kind, delta, idempotency_key) VALUES (?, ?, 'adjustment', 1, 'state-seed')").bind(warehouse_id).bind(product_id).execute(&app.pool).await.unwrap();
    let created = request(&app.router, "POST", "/api/v1/orders", Some(json!({"customer_id":customer_id,"warehouse_id":warehouse_id,"address_id":address_id,"items":[{"product_id":product_id,"quantity":1}]}))).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let order_id = json(created).await["id"].as_i64().unwrap();
    let confirm_uri = format!("/api/v1/orders/{order_id}/confirm");
    let cancel_uri = format!("/api/v1/orders/{order_id}/cancel");
    let gate = std::sync::Arc::new(tokio::sync::Barrier::new(2));
    let confirm_gate = gate.clone();
    let cancel_gate = gate.clone();
    let (confirm, cancel) = tokio::join!(
        async {
            confirm_gate.wait().await;
            request(&app.router, "POST", &confirm_uri, Some(json!({}))).await
        },
        async {
            cancel_gate.wait().await;
            request(&app.router, "POST", &cancel_uri, Some(json!({}))).await
        }
    );
    assert!(
        confirm.status() == StatusCode::OK
            || confirm.status() == StatusCode::CONFLICT
    );
    assert_eq!(cancel.status(), StatusCode::OK);
    let state: String =
        sqlx::query_scalar("SELECT status FROM orders WHERE id=?")
            .bind(order_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(state, "cancelled");
    let quantity: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id=? AND product_id=?",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let ledger: i64 = sqlx::query_scalar(
        "SELECT SUM(delta) FROM inventory_movements WHERE warehouse_id=? AND product_id=?",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!((quantity, ledger), (1, 1));
    app.close().await;
}
