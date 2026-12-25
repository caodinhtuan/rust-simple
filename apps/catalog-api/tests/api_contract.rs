macro_rules! implementation { ($sqlite:meta, $postgres:meta, $backend:ident) => {
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

#[cfg($sqlite)]
#[path = "common/mod.rs"]
mod common;

struct ContractApp {
    router: Router,
    #[cfg($sqlite)]
    v1_app: common::TestApp,
    #[cfg($postgres)]
    pool: sqlx::PgPool,
    #[cfg($postgres)]
    admin_pool: sqlx::PgPool,
    #[cfg($postgres)]
    schema: String,
}

impl ContractApp {
    async fn new() -> Self {
        #[cfg($sqlite)]
        {
            let v1_app = common::TestApp::new().await;
            Self {
                router: v1_app.router.clone(),
                v1_app,
            }
        }

        #[cfg($postgres)]
        {
            use catalog_api::v2::{app, config::Config, db};
            use sqlx::postgres::PgPoolOptions;
            use std::sync::atomic::{AtomicU64, Ordering};

            static SCHEMA_COUNTER: AtomicU64 = AtomicU64::new(0);
            let database_url = std::env::var("CATALOG_V2_TEST_DATABASE_URL")
                .expect("set CATALOG_V2_TEST_DATABASE_URL to a disposable PostgreSQL database");
            let config =
                Config::from_values("127.0.0.1:3001", &database_url, "http://127.0.0.1:8080")
                    .expect("valid PostgreSQL test URL");
            let admin_pool = PgPoolOptions::new()
                .max_connections(2)
                .connect(&config.database_url)
                .await
                .expect("connect to PostgreSQL test database");
            let schema = format!(
                "catalog_contract_{}_{}",
                std::process::id(),
                SCHEMA_COUNTER.fetch_add(1, Ordering::Relaxed)
            );
            let create_schema = format!("CREATE SCHEMA {schema}");
            sqlx::query(sqlx::AssertSqlSafe(create_schema))
                .execute(&admin_pool)
                .await
                .expect("create isolated PostgreSQL schema");
            let pool = db::connect(&config.database_url, &schema)
                .await
                .expect("connect with isolated schema search path");
            db::migrate(&pool).await.expect("run v2 migrations");
            let router = app::build(
                pool.clone(),
                axum::http::HeaderValue::from_static("http://127.0.0.1:8080"),
            );
            Self {
                router,
                pool,
                admin_pool,
                schema,
            }
        }
    }

    async fn close(self) {
        #[cfg($sqlite)]
        self.v1_app.close().await;

        #[cfg($postgres)]
        {
            self.pool.close().await;
            drop(self.router);
            let drop_schema = format!("DROP SCHEMA {} CASCADE", self.schema);
            sqlx::query(sqlx::AssertSqlSafe(drop_schema))
                .execute(&self.admin_pool)
                .await
                .expect("drop isolated PostgreSQL schema");
            self.admin_pool.close().await;
        }
    }
}

async fn request(router: &Router, method: &str, path: &str, body: Option<Value>) -> Response {
    let path = path.replace("/api/v1/", concat!("/api/", stringify!($backend), "/"));
    let mut builder = Request::builder().method(method).uri(&path);
    let body = match body {
        Some(body) => {
            builder = builder.header("content-type", "application/json");
            Body::from(body.to_string())
        }
        None => Body::empty(),
    };
    router
        .clone()
        .oneshot(builder.body(body).expect("build request"))
        .await
        .expect("call API")
}

async fn response_json(response: Response) -> Value {
    let bytes = to_bytes(response.into_body(), 1024 * 1024)
        .await
        .expect("read response body");
    serde_json::from_slice(&bytes).expect("parse JSON body")
}

async fn assert_error(response: Response, expected_status: StatusCode, code: &str) {
    assert_eq!(response.status(), expected_status);
    let body = response_json(response).await;
    assert_eq!(body["error"]["code"], code);
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
}

#[tokio::test]
#[cfg_attr(
    $postgres,
    ignore = "requires disposable PostgreSQL via CATALOG_V2_TEST_DATABASE_URL"
)]
async fn draft_item_edit_is_atomic_preserves_snapshots_and_rejects_closed_orders() {
    let app = ContractApp::new().await;
    #[cfg($sqlite)]
    let pool = &app.v1_app.pool;
    #[cfg($postgres)]
    let pool = &app.pool;
    sqlx::raw_sql(
        "INSERT INTO categories(id,name) VALUES (1,'Edit'); \
         INSERT INTO customers(id,email,full_name,status) VALUES (1,'edit@example.test','Customer','active'); \
         INSERT INTO warehouses(id,code,name,status) VALUES (1,'EDIT','Warehouse','active'); \
         INSERT INTO customer_addresses(id,customer_id,recipient_name,phone,address_line,city) \
         VALUES (1,1,'Recipient','0901234567','Street','City'); \
         INSERT INTO products(id,category_id,sku,name,price_vnd,status) \
         VALUES (1,1,'EDIT-1','First',1000,'active'),(2,1,'EDIT-2','Second',2000,'active'), \
         (3,1,'EDIT-3','Inactive',3000,'inactive'); \
         INSERT INTO inventory_balances(warehouse_id,product_id,quantity) VALUES (1,1,100),(1,2,100);"
    ).execute(pool).await.unwrap();
    let created = request(
        &app.router,
        "POST",
        "/api/v1/orders",
        Some(json!({
            "customer_id":1,"warehouse_id":1,"address_id":1,
            "items":[{"product_id":1,"quantity":2}]
        })),
    )
    .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = response_json(created).await;
    let id = created["id"].as_i64().unwrap();
    let path = format!("/api/v1/orders/{id}/items");
    sqlx::query("UPDATE products SET price_vnd = 9000, name = 'Renamed' WHERE id = 1")
        .execute(pool)
        .await
        .unwrap();
    let changed = request(
        &app.router,
        "PUT",
        &path,
        Some(json!({"items":[
            {"product_id":1,"quantity":3},{"product_id":2,"quantity":4}
        ]})),
    )
    .await;
    assert_eq!(changed.status(), StatusCode::OK);
    let changed = response_json(changed).await;
    assert_eq!(changed["total_vnd"], 11000);
    assert_eq!(changed["items"][0]["unit_price_vnd"], 1000);
    assert_eq!(changed["items"][0]["name_snapshot"], "First");
    assert_eq!(
        changed["items"][0]["created_at"],
        created["items"][0]["created_at"]
    );
    let quantity_path = format!("{path}/1");
    let updated_quantity = request(
        &app.router,
        "PATCH",
        &quantity_path,
        Some(json!({"quantity":4})),
    )
    .await;
    assert_eq!(updated_quantity.status(), StatusCode::OK);
    let changed = response_json(updated_quantity).await;
    assert_eq!(changed["total_vnd"], 12000);
    assert_eq!(changed["items"].as_array().unwrap().len(), 2);
    assert_eq!(changed["items"][0]["unit_price_vnd"], 1000);
    assert_eq!(
        changed["items"][1]["quantity"], 4,
        "editing a quantity preserves other lines"
    );
    assert_error(
        request(
            &app.router,
            "PATCH",
            &format!("{path}/3"),
            Some(json!({"quantity":1})),
        )
        .await,
        StatusCode::NOT_FOUND,
        "not_found",
    )
    .await;
    assert_eq!(
        request(
            &app.router,
            "PATCH",
            &quantity_path,
            Some(json!({"quantity":0}))
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let before_bad_request = changed;
    for payload in [
        json!({"items":[]}),
        json!({"items":(1..=101).map(|id| json!({"product_id":id,"quantity":1})).collect::<Vec<_>>()}),
        json!({"items":[{"product_id":2,"quantity":0}]}),
        json!({"items":[{"product_id":2,"quantity":10001}]}),
        json!({"items":[{"product_id":2,"quantity":1},{"product_id":2,"quantity":2}]}),
        json!({"items":[{"product_id":3,"quantity":1}]}),
        json!({"items":[{"product_id":999999,"quantity":1}]}),
        json!({"items":[{"product_id":2,"quantity":1,"unit_price_vnd":1}]}),
    ] {
        assert_eq!(
            request(&app.router, "PUT", &path, Some(payload))
                .await
                .status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
        let saved =
            response_json(request(&app.router, "GET", &format!("/api/v1/orders/{id}"), None).await)
                .await;
        assert_eq!(
            saved, before_bad_request,
            "invalid edit must not partially change order"
        );
    }
    sqlx::query(
        "UPDATE products SET price_vnd = 9223372036854775807, status = 'active' WHERE id = 3",
    )
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(
        request(
            &app.router,
            "PUT",
            &path,
            Some(json!({"items":[{"product_id":3,"quantity":2}]}))
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        response_json(request(&app.router, "GET", &format!("/api/v1/orders/{id}"), None).await)
            .await,
        before_bad_request,
        "overflow must not partially change order"
    );
    assert_error(
        request(
            &app.router,
            "PUT",
            "/api/v1/orders/999999/items",
            Some(json!({
                "items":[{"product_id":1,"quantity":1}]
            })),
        )
        .await,
        StatusCode::NOT_FOUND,
        "not_found",
    )
    .await;
    // Removing the first product keeps only the second and recomputes the total.
    let replaced = response_json(
        request(
            &app.router,
            "PUT",
            &path,
            Some(json!({
                "items":[{"product_id":2,"quantity":5}]
            })),
        )
        .await,
    )
    .await;
    assert_eq!(replaced["items"].as_array().unwrap().len(), 1);
    assert_eq!(replaced["total_vnd"], 10000);
    let stock: i64 =
        sqlx::query_scalar("SELECT CAST(SUM(quantity) AS BIGINT) FROM inventory_balances")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(stock, 200, "draft edits do not move stock");
    let confirmed = request(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{id}/confirm"),
        Some(json!({})),
    )
    .await;
    assert_eq!(confirmed.status(), StatusCode::OK);
    assert_error(
        request(
            &app.router,
            "PATCH",
            &format!("{path}/2"),
            Some(json!({"quantity":1})),
        )
        .await,
        StatusCode::CONFLICT,
        "invalid_order_state",
    )
    .await;
    assert_error(
        request(
            &app.router,
            "PUT",
            &path,
            Some(json!({"items":[{"product_id":1,"quantity":1}]})),
        )
        .await,
        StatusCode::CONFLICT,
        "invalid_order_state",
    )
    .await;
    let cancelled = request(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{id}/cancel"),
        Some(json!({})),
    )
    .await;
    assert_eq!(cancelled.status(), StatusCode::OK);
    assert_error(
        request(
            &app.router,
            "PUT",
            &path,
            Some(json!({"items":[{"product_id":1,"quantity":1}]})),
        )
        .await,
        StatusCode::CONFLICT,
        "invalid_order_state",
    )
    .await;
    let stock: i64 =
        sqlx::query_scalar("SELECT CAST(SUM(quantity) AS BIGINT) FROM inventory_balances")
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(stock, 200, "cancel restores the edited quantities");
    let openapi =
        response_json(request(&app.router, "GET", "/api-docs/openapi.json", None).await).await;
    assert!(openapi["paths"][concat!("/api/", stringify!($backend), "/orders/{id}/items")]["put"].is_object());
    app.close().await;
}

#[tokio::test]
#[cfg_attr(
    $postgres,
    ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"
)]
async fn category_crud_validation_and_error_contract_matches_both_backends() {
    let app = ContractApp::new().await;

    assert_error(
        request(&app.router, "GET", "/api/v1/categories/not-an-id", None).await,
        StatusCode::BAD_REQUEST,
        "invalid_path",
    )
    .await;
    assert_error(
        request(&app.router, "GET", "/api/v1/categories/1", None).await,
        StatusCode::NOT_FOUND,
        "not_found",
    )
    .await;
    assert_error(
        request(&app.router, "GET", "/api/v1/categories?page=0", None).await,
        StatusCode::BAD_REQUEST,
        "invalid_query",
    )
    .await;
    assert_error(
        request(
            &app.router,
            "POST",
            "/api/v1/categories",
            Some(json!({"name":"  "})),
        )
        .await,
        StatusCode::UNPROCESSABLE_ENTITY,
        "validation_error",
    )
    .await;

    let created = request(
        &app.router,
        "POST",
        "/api/v1/categories",
        Some(json!({"name":"  Contract category  ","description":"shared contract"})),
    )
    .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = response_json(created).await;
    assert_eq!(created["name"], "Contract category");
    assert_eq!(created["description"], "shared contract");
    assert!(created["id"].as_i64().is_some_and(|id| id > 0));
    assert!(created["created_at"].as_str().is_some());
    assert!(created["updated_at"].as_str().is_some());
    let id = created["id"].as_i64().expect("category id");

    let detail = request(
        &app.router,
        "GET",
        &format!("/api/v1/categories/{id}"),
        None,
    )
    .await;
    assert_eq!(detail.status(), StatusCode::OK);
    assert_eq!(response_json(detail).await, created);

    let list = request(
        &app.router,
        "GET",
        "/api/v1/categories?page=1&per_page=20",
        None,
    )
    .await;
    assert_eq!(list.status(), StatusCode::OK);
    let list = response_json(list).await;
    assert_eq!(list["data"], json!([created]));
    assert_eq!(
        list["pagination"],
        json!({"page":1,"per_page":20,"total":1})
    );

    assert_error(
        request(
            &app.router,
            "POST",
            "/api/v1/categories",
            Some(json!({"name":"Contract category"})),
        )
        .await,
        StatusCode::CONFLICT,
        "conflict",
    )
    .await;

    let updated = request(
        &app.router,
        "PUT",
        &format!("/api/v1/categories/{id}"),
        Some(json!({"name":"Updated contract category","description":null})),
    )
    .await;
    assert_eq!(updated.status(), StatusCode::OK);
    let updated = response_json(updated).await;
    assert_eq!(updated["id"], id);
    assert_eq!(updated["name"], "Updated contract category");
    assert_eq!(updated["description"], Value::Null);

    let deleted = request(
        &app.router,
        "DELETE",
        &format!("/api/v1/categories/{id}"),
        None,
    )
    .await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    let deleted_body = to_bytes(deleted.into_body(), 1024)
        .await
        .expect("empty response");
    assert!(deleted_body.is_empty());
    assert_error(
        request(
            &app.router,
            "GET",
            &format!("/api/v1/categories/{id}"),
            None,
        )
        .await,
        StatusCode::NOT_FOUND,
        "not_found",
    )
    .await;

    app.close().await;
}

#[tokio::test]
#[cfg_attr(
    $postgres,
    ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"
)]
async fn commerce_resource_contract_matches_both_backends() {
    let app = ContractApp::new().await;

    let category = request(
        &app.router,
        "POST",
        "/api/v1/categories",
        Some(json!({"name":"Parity category"})),
    )
    .await;
    assert_eq!(category.status(), StatusCode::CREATED);
    let category_id = response_json(category).await["id"]
        .as_i64()
        .expect("category id");

    let brand = request(
        &app.router,
        "POST",
        "/api/v1/brands",
        Some(json!({"name":" Parity brand "})),
    )
    .await;
    assert_eq!(brand.status(), StatusCode::CREATED);
    let brand = response_json(brand).await;
    assert_eq!(brand["name"], "Parity brand");
    let brand_id = brand["id"].as_i64().expect("brand id");
    let brand_update = request(
        &app.router,
        "PUT",
        &format!("/api/v1/brands/{brand_id}"),
        Some(json!({"name":"Parity brand updated"})),
    )
    .await;
    assert_eq!(brand_update.status(), StatusCode::OK);
    assert_eq!(
        response_json(brand_update).await["name"],
        "Parity brand updated"
    );
    let brand_list = request(
        &app.router,
        "GET",
        "/api/v1/brands?page=1&per_page=10",
        None,
    )
    .await;
    assert_eq!(brand_list.status(), StatusCode::OK);
    assert_eq!(response_json(brand_list).await["pagination"]["total"], 1);

    let tag = request(
        &app.router,
        "POST",
        "/api/v1/tags",
        Some(json!({"name":"Parity tag"})),
    )
    .await;
    assert_eq!(tag.status(), StatusCode::CREATED);
    let tag_id = response_json(tag).await["id"].as_i64().expect("tag id");
    let tag_detail = request(&app.router, "GET", &format!("/api/v1/tags/{tag_id}"), None).await;
    assert_eq!(tag_detail.status(), StatusCode::OK);
    assert_eq!(response_json(tag_detail).await["name"], "Parity tag");

    let product = request(
        &app.router,
        "POST",
        "/api/v1/products",
        Some(json!({
            "category_id":category_id,
            "brand_id":brand_id,
            "sku":" parity-001 ",
            "name":" Parity product ",
            "price_vnd":125000,
            "status":"active"
        })),
    )
    .await;
    assert_eq!(product.status(), StatusCode::CREATED);
    let product = response_json(product).await;
    assert_eq!(product["sku"], "PARITY-001");
    assert_eq!(product["name"], "Parity product");
    assert_eq!(product["brand_id"], brand_id);
    let product_id = product["id"].as_i64().expect("product id");
    let product_tags = request(
        &app.router,
        "PUT",
        &format!("/api/v1/products/{product_id}/tags"),
        Some(json!({"tag_ids":[tag_id]})),
    )
    .await;
    assert_eq!(product_tags.status(), StatusCode::OK);
    assert_eq!(response_json(product_tags).await[0]["name"], "Parity tag");
    let product_list = request(
        &app.router,
        "GET",
        &format!("/api/v1/products?page=1&per_page=10&category_id={category_id}&status=active"),
        None,
    )
    .await;
    assert_eq!(product_list.status(), StatusCode::OK);
    assert_eq!(response_json(product_list).await["pagination"]["total"], 1);
    let product_update = request(
        &app.router,
        "PUT",
        &format!("/api/v1/products/{product_id}"),
        Some(json!({
            "category_id":category_id,
            "brand_id":brand_id,
            "sku":"PARITY-001",
            "name":"Parity product updated",
            "price_vnd":130000,
            "status":"active"
        })),
    )
    .await;
    assert_eq!(product_update.status(), StatusCode::OK);
    assert_eq!(
        response_json(product_update).await["name"],
        "Parity product updated"
    );

    let warehouse = request(
        &app.router,
        "POST",
        "/api/v1/warehouses",
        Some(json!({"code":"PARITY-WH","name":"Parity warehouse","status":"active"})),
    )
    .await;
    assert_eq!(warehouse.status(), StatusCode::CREATED);
    let warehouse_id = response_json(warehouse).await["id"]
        .as_i64()
        .expect("warehouse id");
    let adjustment_path = format!("/api/v1/warehouses/{warehouse_id}/inventory-adjustments");
    let adjustment = request(
        &app.router,
        "POST",
        &adjustment_path,
        Some(json!({"product_id":product_id,"delta":5,"idempotency_key":"parity-stock-1"})),
    )
    .await;
    assert_eq!(adjustment.status(), StatusCode::CREATED);
    assert_eq!(response_json(adjustment).await["delta"], 5);
    let balances = request(
        &app.router,
        "GET",
        &format!("/api/v1/warehouses/{warehouse_id}/inventory?page=1&per_page=10"),
        None,
    )
    .await;
    assert_eq!(balances.status(), StatusCode::OK);
    assert_eq!(response_json(balances).await["data"][0]["quantity"], 5);
    let movements = request(
        &app.router,
        "GET",
        &format!("/api/v1/warehouses/{warehouse_id}/movements?product_id={product_id}"),
        None,
    )
    .await;
    assert_eq!(movements.status(), StatusCode::OK);
    assert_eq!(response_json(movements).await["pagination"]["total"], 1);

    let customer = request(
        &app.router,
        "POST",
        "/api/v1/customers",
        Some(
            json!({"email":"parity@example.test","full_name":"Parity customer","status":"active"}),
        ),
    )
    .await;
    assert_eq!(customer.status(), StatusCode::CREATED);
    let customer_id = response_json(customer).await["id"]
        .as_i64()
        .expect("customer id");
    let address_path = format!("/api/v1/customers/{customer_id}/addresses");
    let address = request(
        &app.router,
        "POST",
        &address_path,
        Some(json!({
            "recipient_name":"Parity customer",
            "phone":"0900000000",
            "address_line":"1 Rust Street",
            "city":"Da Nang"
        })),
    )
    .await;
    assert_eq!(address.status(), StatusCode::CREATED);
    let address = response_json(address).await;
    let address_id = address["id"].as_i64().expect("address id");
    let address_detail = request(
        &app.router,
        "GET",
        &format!("{address_path}/{address_id}"),
        None,
    )
    .await;
    assert_eq!(address_detail.status(), StatusCode::OK);
    assert_eq!(
        response_json(address_detail).await["customer_id"],
        customer_id
    );
    let address_list = request(&app.router, "GET", &address_path, None).await;
    assert_eq!(address_list.status(), StatusCode::OK);
    assert_eq!(
        response_json(address_list).await["data"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    let order = request(
        &app.router,
        "POST",
        "/api/v1/orders",
        Some(json!({
            "customer_id":customer_id,
            "warehouse_id":warehouse_id,
            "address_id":address_id,
            "items":[{"product_id":product_id,"quantity":1}]
        })),
    )
    .await;
    assert_eq!(order.status(), StatusCode::CREATED);
    let order = response_json(order).await;
    assert_eq!(order["status"], "draft");
    assert_eq!(order["total_vnd"], 130000);
    assert_eq!(order["items"][0]["sku_snapshot"], "PARITY-001");
    let order_id = order["id"].as_i64().expect("order id");
    let order_detail = request(
        &app.router,
        "GET",
        &format!("/api/v1/orders/{order_id}"),
        None,
    )
    .await;
    assert_eq!(order_detail.status(), StatusCode::OK);
    assert_eq!(
        response_json(order_detail).await["customer_id"],
        customer_id
    );
    let confirmed = request(
        &app.router,
        "POST",
        &format!("/api/v1/orders/{order_id}/confirm"),
        Some(json!({})),
    )
    .await;
    assert_eq!(confirmed.status(), StatusCode::OK);
    assert_eq!(response_json(confirmed).await["status"], "confirmed");

    app.close().await;
}

#[tokio::test]
#[cfg_attr(
    $postgres,
    ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"
)]
async fn admin_read_models_search_beyond_first_page_and_aggregate_all_warehouses() {
    let app = ContractApp::new().await;
    #[cfg($sqlite)]
    let pool = &app.v1_app.pool;
    #[cfg($postgres)]
    let pool = &app.pool;
    for id in 1..=121 {
        let fixture = format!(
            "INSERT INTO categories(id,name) VALUES ({id},'Category {id:03}'); INSERT INTO tags(id,name) VALUES ({id},'Tag {id:03}'); INSERT INTO customers(id,email,full_name,status) VALUES ({id},'fixture{id}@example.com','Customer {id:03}','active');"
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(fixture))
            .execute(pool)
            .await
            .expect("seed isolated fixture");
    }
    for id in 1..=12 {
        let fixture = format!(
            "INSERT INTO warehouses(id,code,name,status) VALUES ({id},'WH-{id:03}','Warehouse {id:03}','active');"
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(fixture))
            .execute(pool)
            .await
            .unwrap();
    }
    sqlx::raw_sql("INSERT INTO categories(id,name) VALUES (122,'Literal 100%_!'); INSERT INTO products(id,category_id,sku,name,price_vnd,status) VALUES (1,121,'OPT-001','Product','1000','active'); INSERT INTO inventory_balances(warehouse_id,product_id,quantity) VALUES (12,1,9007199254740993),(1,1,10); INSERT INTO customer_addresses(id,customer_id,recipient_name,phone,address_line,city) VALUES (1,121,'Recipient','0901234567','Street','City');").execute(pool).await.unwrap();
    for id in 1..=121 {
        let customer = if id == 1 { 121 } else { 1 };
        let fixture = format!(
            "INSERT INTO orders(id,customer_id,warehouse_id,status,total_vnd,recipient_name,phone,address_line,city) VALUES ({id},{customer},12,'draft',1000,'Recipient','0901234567','Street','City');"
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(fixture))
            .execute(pool)
            .await
            .unwrap();
    }
    let get = |path: String| {
        let router = app.router.clone();
        async move {
            let response = request(&router, "GET", &path, None).await;
            assert_eq!(response.status(), StatusCode::OK, "{path}");
            response_json(response).await
        }
    };
    let found = get("/api/v1/orders?q=Customer%20121&status=draft".to_owned()).await;
    assert_eq!(found["pagination"]["total"], 1);
    assert_eq!(found["data"][0]["id"], 1);
    assert_eq!(found["data"][0]["customer_name"], "Customer 121");
    assert_eq!(found["data"][0]["warehouse_name"], "Warehouse 012");
    let first = get("/api/v1/orders?per_page=100".to_owned()).await;
    let second = get("/api/v1/orders?per_page=100&page=2".to_owned()).await;
    assert_eq!(first["pagination"]["total"], 121);
    assert_eq!(second["data"].as_array().unwrap().len(), 21);
    let ids = first["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_i64().unwrap())
        .collect::<std::collections::HashSet<_>>();
    assert!(
        second["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| !ids.contains(&row["id"].as_i64().unwrap()))
    );
    let lookup = get("/api/v1/lookups/categories?q=121".to_owned()).await;
    assert_eq!(lookup["data"][0]["label"], "Category 121");
    let literal = get("/api/v1/lookups/categories?q=%25_!".to_owned()).await;
    assert_eq!(literal["pagination"]["total"], 1);
    let selected = get("/api/v1/lookups/tags?ids=121&per_page=1".to_owned()).await;
    assert_eq!(selected["data"][0]["id"], 121);
    let addresses = get("/api/v1/lookups/addresses?customer_id=1&ids=1".to_owned()).await;
    assert_eq!(addresses["pagination"]["total"], 0);
    for path in [
        "/api/v1/lookups/not-a-table",
        "/api/v1/lookups/categories?ids=0",
        "/api/v1/lookups/addresses",
        "/api/v1/lookups/tags?status=active",
        "/api/v1/orders?status=wrong",
    ] {
        let response = request(&app.router, "GET", path, None).await;
        assert!(response.status().is_client_error(), "{path}");
    }
    let summary = get("/api/v1/dashboard/summary".to_owned()).await;
    assert_eq!(summary["stock"][0]["label"], "Warehouse 012");
    assert_eq!(summary["stock"][0]["value"], 9_007_199_254_740_993_i64);
    assert_eq!(summary["orders"][0]["value"], 121);
    assert_eq!(summary["warehouses"][0]["value"], 12);
    app.close().await;
}

#[tokio::test]
#[cfg_attr(
    $postgres,
    ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"
)]
async fn dashboard_distinguishes_empty_data_and_zero_stock_from_unavailable() {
    let app = ContractApp::new().await;
    let empty = request(&app.router, "GET", "/api/v1/dashboard/summary", None).await;
    assert_eq!(empty.status(), StatusCode::OK);
    assert_eq!(
        response_json(empty).await,
        json!({"orders":[],"products":[],"warehouses":[],"stock":[]})
    );

    let warehouse = request(
        &app.router,
        "POST",
        "/api/v1/warehouses",
        Some(json!({"code":"EMPTY-WH","name":"Empty warehouse","status":"active"})),
    )
    .await;
    assert_eq!(warehouse.status(), StatusCode::CREATED);
    let summary = request(&app.router, "GET", "/api/v1/dashboard/summary", None).await;
    assert_eq!(summary.status(), StatusCode::OK);
    let summary = response_json(summary).await;
    assert_eq!(
        summary["stock"],
        json!([{"label":"Empty warehouse","value":0}])
    );
    assert_eq!(summary["warehouses"], json!([{"label":"active","value":1}]));
    assert_eq!(summary["orders"], json!([]));
    assert_eq!(summary["products"], json!([]));
    app.close().await;
}

#[tokio::test]
#[cfg_attr(
    $postgres,
    ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"
)]
async fn optimized_inventory_lookup_and_batch_order_contract() {
    let app = ContractApp::new().await;
    #[cfg($sqlite)]
    let pool = &app.v1_app.pool;
    #[cfg($postgres)]
    let pool = &app.pool;
    sqlx::raw_sql("INSERT INTO categories(id,name) VALUES (1,'Batch'); INSERT INTO customers(id,email,full_name,status) VALUES (1,'batch@example.test','Batch customer','active'); INSERT INTO warehouses(id,code,name,status) VALUES (1,'BATCH','Batch warehouse','active'),(2,'EMPTY','Empty warehouse','active'); INSERT INTO customer_addresses(id,customer_id,recipient_name,phone,address_line,city) VALUES (1,1,'Recipient','0901234567','Street','City');")
        .execute(pool).await.unwrap();
    for id in 1..=121 {
        let fixture = format!(
            "INSERT INTO products(id,category_id,sku,name,price_vnd,status) VALUES ({id},1,'BATCH-{id:03}','Batch {id:03}',1000,'active'); INSERT INTO inventory_balances(warehouse_id,product_id,quantity) VALUES (1,{id},2); INSERT INTO inventory_movements(id,warehouse_id,product_id,kind,delta,idempotency_key) VALUES ({id},1,{id},'adjustment',2,'fixture-{id}');"
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(fixture))
            .execute(pool)
            .await
            .unwrap();
    }
    let get = |path: String| {
        let router = app.router.clone();
        async move {
            let response = request(&router, "GET", &path, None).await;
            assert_eq!(response.status(), StatusCode::OK, "{path}");
            response_json(response).await
        }
    };
    let balances = get("/api/v1/warehouses/1/inventory?per_page=100&page=2".into()).await;
    assert_eq!(balances["data"].as_array().unwrap().len(), 21);
    assert_eq!(balances["pagination"]["total"], 121);
    assert_eq!(
        balances["total_quantity"], 242,
        "sum includes rows outside the page"
    );
    let outside = get("/api/v1/warehouses/1/inventory?page=100".into()).await;
    assert_eq!(outside["data"], json!([]));
    assert_eq!(outside["total_quantity"], 242);
    let empty = get("/api/v1/warehouses/2/inventory".into()).await;
    assert_eq!(empty["total_quantity"], 0);
    assert_eq!(empty["pagination"]["total"], 0);
    let selected = get("/api/v1/warehouses/1/inventory?product_id=121&per_page=1".into()).await;
    assert_eq!(selected["data"].as_array().unwrap().len(), 1);
    assert_eq!(selected["data"][0]["product_id"], 121);
    assert_eq!(selected["total_quantity"], 2);
    assert_eq!(selected["pagination"]["total"], 1);
    let unstocked = get("/api/v1/warehouses/2/inventory?product_id=121&per_page=1".into()).await;
    assert_eq!(unstocked["data"], json!([]));
    assert_eq!(unstocked["total_quantity"], 0);
    for product_id in ["0", "-1", "invalid"] {
        let response = request(
            &app.router,
            "GET",
            &format!("/api/v1/warehouses/1/inventory?product_id={product_id}"),
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }
    let newest = get("/api/v1/warehouses/1/movements?newest_first=true&per_page=100".into()).await;
    assert_eq!(newest["data"][0]["id"], 121);
    assert_eq!(newest["data"][99]["id"], 22);
    let older =
        get("/api/v1/warehouses/1/movements?newest_first=true&per_page=100&page=2".into()).await;
    assert_eq!(older["data"][0]["id"], 21);
    assert_eq!(older["data"].as_array().unwrap().len(), 21);
    let filtered =
        get("/api/v1/warehouses/1/movements?newest_first=true&product_id=121".into()).await;
    assert_eq!(filtered["pagination"]["total"], 1);
    let ascending = get("/api/v1/warehouses/1/movements?per_page=1".into()).await;
    assert_eq!(
        ascending["data"][0]["id"], 1,
        "default API ordering stays compatible"
    );

    let dropdown = get("/api/v1/lookups/products?count=false&per_page=100".into()).await;
    assert_eq!(dropdown["data"].as_array().unwrap().len(), 100);
    assert_eq!(dropdown["pagination"]["has_more"], true);
    assert!(
        dropdown["pagination"].get("total").is_none(),
        "no fabricated total for a count-free read"
    );
    let last = get("/api/v1/lookups/products?count=false&per_page=100&page=2".into()).await;
    assert_eq!(last["data"][0]["id"], 101);
    assert_eq!(last["pagination"]["has_more"], false);
    let hydration = get("/api/v1/lookups/products?ids=121,1,999&per_page=1&page=2".into()).await;
    assert_eq!(hydration["data"][0]["id"], 121);
    assert_eq!(hydration["pagination"]["total"], 2);
    assert_eq!(hydration["pagination"]["has_more"], false);
    let no_matches =
        get("/api/v1/lookups/products?ids=1,121&status=inactive&count=false".into()).await;
    assert_eq!(no_matches["data"], json!([]));
    let count = get("/api/v1/lookups/products?per_page=100".into()).await;
    assert_eq!(count["pagination"]["total"], 121);

    let items: Vec<_> = (1..=100)
        .map(|id| json!({"product_id":id,"quantity":2}))
        .collect();
    let body = json!({"customer_id":1,"warehouse_id":1,"address_id":1,"items":items});
    let created = request(&app.router, "POST", "/api/v1/orders", Some(body.clone())).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = response_json(created).await;
    assert_eq!(created["items"].as_array().unwrap().len(), 100);
    assert_eq!(created["total_vnd"], 200_000);
    for (index, item) in created["items"].as_array().unwrap().iter().enumerate() {
        assert_eq!(item["product_id"], index + 1);
        assert_eq!(item["quantity"], 2);
        assert_eq!(item["sku_snapshot"], format!("BATCH-{:03}", index + 1));
    }
    // Inject an actual database failure into the line-item statement. The order
    // header and every item must roll back together on both backends.
    sqlx::query("CREATE UNIQUE INDEX batch_failure_fixture ON order_items(product_id) WHERE product_id = 100")
        .execute(pool).await.unwrap();
    let failed = request(&app.router, "POST", "/api/v1/orders", Some(body)).await;
    assert!(!failed.status().is_success());
    let order_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM orders")
        .fetch_one(pool)
        .await
        .unwrap();
    let item_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM order_items")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(
        order_count, 1,
        "failed item batch must not leave an order header"
    );
    assert_eq!(
        item_count, 100,
        "failed item batch must not leave partial items"
    );
    app.close().await;
}

#[tokio::test]
#[cfg_attr(
    $postgres,
    ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"
)]
async fn reset_clears_all_catalog_state_restarts_ids_and_rolls_back_external_fk_conflicts() {
    #[cfg($sqlite)]
    use catalog_api::seeder;
    use catalog_api::$backend::reset;
    #[cfg($postgres)]
    use catalog_api::v2::seeder;
    let app = ContractApp::new().await;
    #[cfg($sqlite)]
    let pool = &app.v1_app.pool;
    #[cfg($postgres)]
    let pool = &app.pool;
    let first = seeder::seed_demo_data(pool).await.unwrap();
    let before = reset::counts(pool).await.unwrap();
    assert_eq!(before.len(), 13);
    assert!(
        before.iter().all(|(_, count)| *count > 0),
        "fixture covers every Catalog table including seed ownership"
    );
    assert_eq!(
        before,
        reset::counts(pool).await.unwrap(),
        "preview must not delete rows"
    );
    let migrations_before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations")
        .fetch_one(pool)
        .await
        .unwrap();
    sqlx::query("CREATE TABLE unrelated_state (id BIGINT PRIMARY KEY)")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO unrelated_state VALUES (77)")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("CREATE TABLE external_reference (category_id BIGINT REFERENCES categories(id))")
        .execute(pool)
        .await
        .unwrap();
    let reference = format!(
        "INSERT INTO external_reference VALUES ({})",
        first.category_id
    );
    sqlx::query(sqlx::AssertSqlSafe(reference))
        .execute(pool)
        .await
        .unwrap();
    assert!(
        reset::reset_data(pool).await.is_err(),
        "no CASCADE into an unrelated table"
    );
    assert_eq!(
        reset::counts(pool).await.unwrap(),
        before,
        "failed reset must roll back ALL deletes"
    );
    sqlx::query("DROP TABLE external_reference")
        .execute(pool)
        .await
        .unwrap();
    reset::reset_data(pool).await.unwrap();
    assert!(
        reset::counts(pool)
            .await
            .unwrap()
            .iter()
            .all(|(_, count)| *count == 0)
    );
    let migrations_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(migrations_before, migrations_after);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT id FROM unrelated_state")
            .fetch_one(pool)
            .await
            .unwrap(),
        77
    );
    // Empty resets are repeatable; seed ownership was removed, so rebuilding demo
    // data must produce a complete, usable dataset with fresh identity values.
    reset::reset_data(pool).await.unwrap();
    let fresh = seeder::seed_demo_data(pool).await.unwrap();
    assert_eq!(fresh.category_id, 1);
    assert_eq!(fresh.product_id, 1);
    assert_eq!(fresh.customer_id, 1);
    assert_eq!(fresh.address_id, 1);
    assert_eq!(fresh.warehouse_id, 1);
    assert_eq!(fresh.order_id, 1);
    assert_eq!(reset::counts(pool).await.unwrap(), before);
    let seeded = reset::counts(pool).await.unwrap();
    seeder::seed_demo_data(pool).await.unwrap();
    assert_eq!(
        reset::counts(pool).await.unwrap(),
        seeded,
        "seeding remains idempotent after reset"
    );
    app.close().await;
}

}; }
