use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use catalog_api::v2::{app, config::Config, db};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::sync::atomic::{AtomicU64, Ordering};
use tower::ServiceExt;

static SCHEMA_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TestApp {
    router: Router,
    pool: PgPool,
    admin_pool: PgPool,
    schema: String,
}

impl TestApp {
    async fn new() -> Self {
        let database_url = std::env::var("CATALOG_V2_TEST_DATABASE_URL")
            .expect("set CATALOG_V2_TEST_DATABASE_URL to a disposable PostgreSQL database URL");
        let config = Config::from_values(
            "127.0.0.1:3001",
            &database_url,
            "http://127.0.0.1:8080",
        )
        .expect("valid PostgreSQL test URL");
        let admin_pool = PgPoolOptions::new()
            .max_connections(2)
            .connect(&config.database_url)
            .await
            .expect("connect to PostgreSQL test database");
        let schema = format!(
            "catalog_test_{}_{}",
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
        Self { router, pool, admin_pool, schema }
    }

    async fn close(self) {
        self.pool.close().await;
        drop(self.router);
        let drop_schema = format!("DROP SCHEMA {} CASCADE", self.schema);
        sqlx::query(sqlx::AssertSqlSafe(drop_schema))
            .execute(&self.admin_pool)
            .await
            .expect("drop isolated test schema");
        self.admin_pool.close().await;
    }
}

async fn request(
    router: &Router,
    method: &str,
    path: &str,
    json: Option<serde_json::Value>,
) -> Response {
    let mut builder = Request::builder().method(method).uri(path);
    let body = if let Some(json) = json {
        builder = builder.header("content-type", "application/json");
        Body::from(json.to_string())
    } else {
        Body::empty()
    };
    router
        .clone()
        .oneshot(builder.body(body).expect("build request"))
        .await
        .expect("call API")
}

async fn json(response: Response) -> serde_json::Value {
    let body = to_bytes(response.into_body(), 1024 * 1024)
        .await
        .expect("read response");
    serde_json::from_slice(&body).expect("parse JSON response")
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"]
async fn postgres_category_crud_preserves_the_v1_http_contract() {
    let app = TestApp::new().await;
    let openapi =
        request(&app.router, "GET", "/api-docs/openapi.json", None).await;
    assert_eq!(openapi.status(), StatusCode::OK);
    let openapi = json(openapi).await;
    assert_eq!(openapi["info"]["version"], "2.0.0");
    for path in [
        "/api/v2/categories",
        "/api/v2/products",
        "/api/v2/customers/{id}/addresses",
        "/api/v2/warehouses/{warehouse_id}/inventory-adjustments",
        "/api/v2/orders/{id}/confirm",
    ] {
        assert!(
            openapi["paths"][path].is_object(),
            "missing OpenAPI path {path}"
        );
    }
    assert_eq!(
        openapi["paths"]["/api/v2/learning/chapters"].is_object(),
        cfg!(feature = "lab"),
        "learning routes follow the selected build feature"
    );
    let created = request(
        &app.router,
        "POST",
        "/api/v2/categories",
        Some(serde_json::json!({"name":"  PostgreSQL  ","description":"v2"})),
    )
    .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = json(created).await;
    assert_eq!(created["name"], "PostgreSQL");
    assert_eq!(created["description"], "v2");
    let id = created["id"].as_i64().expect("category id");

    let detail = request(
        &app.router,
        "GET",
        &format!("/api/v2/categories/{id}"),
        None,
    )
    .await;
    assert_eq!(detail.status(), StatusCode::OK);
    assert_eq!(json(detail).await, created);

    let listed = request(
        &app.router,
        "GET",
        "/api/v2/categories?page=1&per_page=5&q=SQL",
        None,
    )
    .await;
    assert_eq!(listed.status(), StatusCode::OK);
    let listed = json(listed).await;
    assert_eq!(listed["data"].as_array().expect("page data").len(), 1);
    assert_eq!(listed["pagination"]["total"], 1);

    let updated = request(
        &app.router,
        "PUT",
        &format!("/api/v2/categories/{id}"),
        Some(serde_json::json!({"name":"Updated","description":null})),
    )
    .await;
    assert_eq!(updated.status(), StatusCode::OK);
    assert_eq!(json(updated).await["name"], "Updated");

    let brand = request(
        &app.router,
        "POST",
        "/api/v2/brands",
        Some(serde_json::json!({"name":"  Example Brand  "})),
    )
    .await;
    assert_eq!(brand.status(), StatusCode::CREATED);
    let brand_id = json(brand).await["id"].as_i64().expect("brand id");
    let tag = request(
        &app.router,
        "POST",
        "/api/v2/tags",
        Some(serde_json::json!({"name":"  Featured  "})),
    )
    .await;
    assert_eq!(tag.status(), StatusCode::CREATED);
    let tag_id = json(tag).await["id"].as_i64().expect("tag id");

    let product = request(
        &app.router,
        "POST",
        "/api/v2/products",
        Some(serde_json::json!({
            "category_id": id,
            "brand_id": brand_id,
            "sku": "  v2-001 ",
            "name": "  Product v2  ",
            "price_vnd": 125000,
            "status": "active"
        })),
    )
    .await;
    assert_eq!(product.status(), StatusCode::CREATED);
    let product = json(product).await;
    assert_eq!(product["sku"], "V2-001");
    assert_eq!(product["name"], "Product v2");
    assert_eq!(product["brand_id"], brand_id);
    let product_id = product["id"].as_i64().expect("product id");

    let assigned_tags = request(
        &app.router,
        "PUT",
        &format!("/api/v2/products/{product_id}/tags"),
        Some(serde_json::json!({"tag_ids":[tag_id]})),
    )
    .await;
    assert_eq!(assigned_tags.status(), StatusCode::OK);
    assert_eq!(json(assigned_tags).await[0]["name"], "Featured");

    let product_detail = request(
        &app.router,
        "GET",
        &format!("/api/v2/products/{product_id}"),
        None,
    )
    .await;
    assert_eq!(product_detail.status(), StatusCode::OK);
    assert_eq!(json(product_detail).await["tags"][0]["id"], tag_id);

    let product_list = request(
        &app.router,
        "GET",
        &format!(
            "/api/v2/products?page=1&per_page=10&category_id={id}&status=active"
        ),
        None,
    )
    .await;
    assert_eq!(product_list.status(), StatusCode::OK);
    assert_eq!(json(product_list).await["pagination"]["total"], 1);

    let product_update = request(
        &app.router,
        "PUT",
        &format!("/api/v2/products/{product_id}"),
        Some(serde_json::json!({
            "category_id": id,
            "brand_id": brand_id,
            "sku": "V2-001",
            "name": "Updated product",
            "price_vnd": 130000,
            "status": "active"
        })),
    )
    .await;
    assert_eq!(product_update.status(), StatusCode::OK);
    assert_eq!(json(product_update).await["name"], "Updated product");

    let warehouse = request(
        &app.router,
        "POST",
        "/api/v2/warehouses",
        Some(serde_json::json!({
            "code":"V2-WH-1",
            "name":"V2 Warehouse",
            "status":"active"
        })),
    )
    .await;
    assert_eq!(warehouse.status(), StatusCode::CREATED);
    let warehouse_id =
        json(warehouse).await["id"].as_i64().expect("warehouse id");
    let adjustment_path =
        format!("/api/v2/warehouses/{warehouse_id}/inventory-adjustments");
    let adjustment_body = serde_json::json!({
        "product_id":product_id,
        "delta":7,
        "idempotency_key":"v2-adjust-1"
    });
    let adjustment = request(
        &app.router,
        "POST",
        &adjustment_path,
        Some(adjustment_body.clone()),
    )
    .await;
    assert_eq!(adjustment.status(), StatusCode::CREATED);
    assert_eq!(json(adjustment).await["delta"], 7);
    let replay =
        request(&app.router, "POST", &adjustment_path, Some(adjustment_body))
            .await;
    assert_eq!(replay.status(), StatusCode::OK);
    let replay = json(replay).await;
    let conflict = request(
        &app.router,
        "POST",
        &adjustment_path,
        Some(serde_json::json!({
            "product_id":product_id,
            "delta":8,
            "idempotency_key":"v2-adjust-1"
        })),
    )
    .await;
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    let insufficient = request(
        &app.router,
        "POST",
        &adjustment_path,
        Some(serde_json::json!({
            "product_id":product_id,
            "delta":-8,
            "idempotency_key":"v2-adjust-2"
        })),
    )
    .await;
    assert_eq!(insufficient.status(), StatusCode::CONFLICT);

    let balance = request(
        &app.router,
        "GET",
        &format!(
            "/api/v2/warehouses/{warehouse_id}/inventory?page=1&per_page=10"
        ),
        None,
    )
    .await;
    assert_eq!(balance.status(), StatusCode::OK);
    assert_eq!(json(balance).await["data"][0]["quantity"], 7);
    let movements = request(
        &app.router,
        "GET",
        &format!("/api/v2/warehouses/{warehouse_id}/movements?product_id={product_id}"),
        None,
    )
    .await;
    assert_eq!(movements.status(), StatusCode::OK);
    let movements = json(movements).await;
    assert_eq!(movements["pagination"]["total"], 1);
    assert_eq!(replay["id"], movements["data"][0]["id"]);

    let order_customer = request(
        &app.router,
        "POST",
        "/api/v2/customers",
        Some(serde_json::json!({
            "email":"order-v2@example.test",
            "full_name":"Order V2 Customer",
            "status":"active"
        })),
    )
    .await;
    assert_eq!(order_customer.status(), StatusCode::CREATED);
    let order_customer = json(order_customer).await;
    let order_customer_id =
        order_customer["id"].as_i64().expect("order customer id");
    let order_address = request(
        &app.router,
        "POST",
        &format!("/api/v2/customers/{order_customer_id}/addresses"),
        Some(serde_json::json!({
            "recipient_name":"Order V2 Customer",
            "phone":"0900000000",
            "address_line":"3 Rust Street",
            "city":"Da Nang"
        })),
    )
    .await;
    assert_eq!(order_address.status(), StatusCode::CREATED);
    let order_address_id = json(order_address).await["id"]
        .as_i64()
        .expect("order address id");
    let order = request(
        &app.router,
        "POST",
        "/api/v2/orders",
        Some(serde_json::json!({
            "customer_id":order_customer_id,
            "warehouse_id":warehouse_id,
            "address_id":order_address_id,
            "items":[{"product_id":product_id,"quantity":2}]
        })),
    )
    .await;
    assert_eq!(order.status(), StatusCode::CREATED);
    let order = json(order).await;
    assert_eq!(order["status"], "draft");
    assert_eq!(order["total_vnd"], 260000);
    assert_eq!(order["items"][0]["sku_snapshot"], "V2-001");
    let order_id = order["id"].as_i64().expect("order id");

    let confirmed = request(
        &app.router,
        "POST",
        &format!("/api/v2/orders/{order_id}/confirm"),
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(confirmed.status(), StatusCode::OK);
    assert_eq!(json(confirmed).await["status"], "confirmed");
    let confirmed_again = request(
        &app.router,
        "POST",
        &format!("/api/v2/orders/{order_id}/confirm"),
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(confirmed_again.status(), StatusCode::OK);
    let cancelled = request(
        &app.router,
        "POST",
        &format!("/api/v2/orders/{order_id}/cancel"),
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(cancelled.status(), StatusCode::OK);
    assert_eq!(json(cancelled).await["status"], "cancelled");
    let reconfirm = request(
        &app.router,
        "POST",
        &format!("/api/v2/orders/{order_id}/confirm"),
        Some(serde_json::json!({})),
    )
    .await;
    assert_eq!(reconfirm.status(), StatusCode::CONFLICT);
    let order_list =
        request(&app.router, "GET", "/api/v2/orders?status=cancelled", None)
            .await;
    assert_eq!(order_list.status(), StatusCode::OK);
    assert_eq!(json(order_list).await["pagination"]["total"], 1);

    let cleanup_category = request(
        &app.router,
        "POST",
        "/api/v2/categories",
        Some(serde_json::json!({"name":"V2 Cleanup Category"})),
    )
    .await;
    assert_eq!(cleanup_category.status(), StatusCode::CREATED);
    let cleanup_category_id = json(cleanup_category).await["id"]
        .as_i64()
        .expect("cleanup category id");
    let cleanup_brand = request(
        &app.router,
        "POST",
        "/api/v2/brands",
        Some(serde_json::json!({"name":"V2 Cleanup Brand"})),
    )
    .await;
    assert_eq!(cleanup_brand.status(), StatusCode::CREATED);
    let cleanup_brand_id = json(cleanup_brand).await["id"]
        .as_i64()
        .expect("cleanup brand id");
    let cleanup_product = request(
        &app.router,
        "POST",
        "/api/v2/products",
        Some(serde_json::json!({
            "category_id":cleanup_category_id,
            "brand_id":cleanup_brand_id,
            "sku":"V2-CLEAN",
            "name":"Cleanup fixture",
            "price_vnd":10,
            "status":"active"
        })),
    )
    .await;
    assert_eq!(cleanup_product.status(), StatusCode::CREATED);
    let cleanup_product_id = json(cleanup_product).await["id"]
        .as_i64()
        .expect("cleanup product id");
    let product_delete = request(
        &app.router,
        "DELETE",
        &format!("/api/v2/products/{cleanup_product_id}"),
        None,
    )
    .await;
    assert_eq!(product_delete.status(), StatusCode::NO_CONTENT);

    let tag_delete = request(
        &app.router,
        "DELETE",
        &format!("/api/v2/tags/{tag_id}"),
        None,
    )
    .await;
    assert_eq!(tag_delete.status(), StatusCode::NO_CONTENT);
    let brand_delete = request(
        &app.router,
        "DELETE",
        &format!("/api/v2/brands/{cleanup_brand_id}"),
        None,
    )
    .await;
    assert_eq!(brand_delete.status(), StatusCode::NO_CONTENT);

    let deleted = request(
        &app.router,
        "DELETE",
        &format!("/api/v2/categories/{cleanup_category_id}"),
        None,
    )
    .await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    let missing = request(
        &app.router,
        "GET",
        &format!("/api/v2/categories/{cleanup_category_id}"),
        None,
    )
    .await;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    let customer = request(
        &app.router,
        "POST",
        "/api/v2/customers",
        Some(serde_json::json!({
            "email":" V2.Customer@Example.COM ",
            "full_name":"  V2 Customer ",
            "status":"active"
        })),
    )
    .await;
    assert_eq!(customer.status(), StatusCode::CREATED);
    let customer = json(customer).await;
    assert_eq!(customer["email"], "v2.customer@example.com");
    assert_eq!(customer["full_name"], "V2 Customer");
    let customer_id = customer["id"].as_i64().expect("customer id");

    let customer_list = request(
        &app.router,
        "GET",
        "/api/v2/customers?page=1&per_page=5&status=active",
        None,
    )
    .await;
    assert_eq!(customer_list.status(), StatusCode::OK);
    assert_eq!(json(customer_list).await["pagination"]["total"], 2);

    let address = request(
        &app.router,
        "POST",
        &format!("/api/v2/customers/{customer_id}/addresses"),
        Some(serde_json::json!({
            "recipient_name":"V2 Customer",
            "phone":"0900000000",
            "address_line":"1 Rust Street",
            "city":"Da Nang"
        })),
    )
    .await;
    assert_eq!(address.status(), StatusCode::CREATED);
    let address = json(address).await;
    assert_eq!(address["customer_id"], customer_id);
    let address_id = address["id"].as_i64().expect("address id");

    let address_list = request(
        &app.router,
        "GET",
        &format!(
            "/api/v2/customers/{customer_id}/addresses?page=1&per_page=10"
        ),
        None,
    )
    .await;
    assert_eq!(address_list.status(), StatusCode::OK);
    assert_eq!(json(address_list).await["pagination"]["total"], 1);

    let foreign_owner = customer_id + 1000;
    let wrong_owner = request(
        &app.router,
        "GET",
        &format!("/api/v2/customers/{foreign_owner}/addresses/{address_id}"),
        None,
    )
    .await;
    assert_eq!(wrong_owner.status(), StatusCode::NOT_FOUND);

    let address_update = request(
        &app.router,
        "PUT",
        &format!("/api/v2/customers/{customer_id}/addresses/{address_id}"),
        Some(serde_json::json!({
            "recipient_name":"Updated Customer",
            "phone":"0900000001",
            "address_line":"2 Rust Street",
            "city":"Ha Noi"
        })),
    )
    .await;
    assert_eq!(address_update.status(), StatusCode::OK);
    assert_eq!(json(address_update).await["city"], "Ha Noi");

    let customer_update = request(
        &app.router,
        "PUT",
        &format!("/api/v2/customers/{customer_id}"),
        Some(serde_json::json!({
            "email":"v2.customer@example.com",
            "full_name":"Updated V2 Customer",
            "status":"inactive"
        })),
    )
    .await;
    assert_eq!(customer_update.status(), StatusCode::OK);
    assert_eq!(json(customer_update).await["status"], "inactive");

    let address_delete = request(
        &app.router,
        "DELETE",
        &format!("/api/v2/customers/{customer_id}/addresses/{address_id}"),
        None,
    )
    .await;
    assert_eq!(address_delete.status(), StatusCode::NO_CONTENT);
    let customer_delete = request(
        &app.router,
        "DELETE",
        &format!("/api/v2/customers/{customer_id}"),
        None,
    )
    .await;
    assert_eq!(customer_delete.status(), StatusCode::NO_CONTENT);
    app.close().await;
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"]
async fn postgres_named_entity_warehouse_and_order_reads_cover_crud_routes() {
    let app = TestApp::new().await;

    let category = request(
        &app.router,
        "POST",
        "/api/v2/categories",
        Some(serde_json::json!({"name":"CRUD coverage"})),
    )
    .await;
    let category_id = json(category).await["id"].as_i64().expect("category id");

    let brand = request(
        &app.router,
        "POST",
        "/api/v2/brands",
        Some(serde_json::json!({"name":"Initial brand"})),
    )
    .await;
    assert_eq!(brand.status(), StatusCode::CREATED);
    let brand_id = json(brand).await["id"].as_i64().expect("brand id");
    let brand_detail = request(
        &app.router,
        "GET",
        &format!("/api/v2/brands/{brand_id}"),
        None,
    )
    .await;
    assert_eq!(brand_detail.status(), StatusCode::OK);
    assert_eq!(json(brand_detail).await["name"], "Initial brand");
    let brand_update = request(
        &app.router,
        "PUT",
        &format!("/api/v2/brands/{brand_id}"),
        Some(serde_json::json!({"name":"Updated brand"})),
    )
    .await;
    assert_eq!(brand_update.status(), StatusCode::OK);
    assert_eq!(json(brand_update).await["name"], "Updated brand");
    let brand_list = request(
        &app.router,
        "GET",
        "/api/v2/brands?page=1&per_page=10",
        None,
    )
    .await;
    assert_eq!(brand_list.status(), StatusCode::OK);
    assert_eq!(json(brand_list).await["pagination"]["total"], 1);

    let tag = request(
        &app.router,
        "POST",
        "/api/v2/tags",
        Some(serde_json::json!({"name":"Initial tag"})),
    )
    .await;
    assert_eq!(tag.status(), StatusCode::CREATED);
    let tag_id = json(tag).await["id"].as_i64().expect("tag id");
    let tag_update = request(
        &app.router,
        "PUT",
        &format!("/api/v2/tags/{tag_id}"),
        Some(serde_json::json!({"name":"Updated tag"})),
    )
    .await;
    assert_eq!(tag_update.status(), StatusCode::OK);
    assert_eq!(json(tag_update).await["name"], "Updated tag");
    let tag_list =
        request(&app.router, "GET", "/api/v2/tags?page=1&per_page=10", None)
            .await;
    assert_eq!(tag_list.status(), StatusCode::OK);
    assert_eq!(json(tag_list).await["pagination"]["total"], 1);

    let product = request(
        &app.router,
        "POST",
        "/api/v2/products",
        Some(serde_json::json!({
            "category_id":category_id,
            "brand_id":brand_id,
            "sku":"CRUD-COVERAGE-1",
            "name":"CRUD coverage product",
            "price_vnd":500,
            "status":"active"
        })),
    )
    .await;
    assert_eq!(product.status(), StatusCode::CREATED);
    let product_id = json(product).await["id"].as_i64().expect("product id");
    let product_tags = request(
        &app.router,
        "PUT",
        &format!("/api/v2/products/{product_id}/tags"),
        Some(serde_json::json!({"tag_ids":[tag_id]})),
    )
    .await;
    assert_eq!(product_tags.status(), StatusCode::OK);
    assert_eq!(json(product_tags).await[0]["name"], "Updated tag");

    let warehouse = request(
        &app.router,
        "POST",
        "/api/v2/warehouses",
        Some(serde_json::json!({"code":"CRUD-WH-1","name":"Initial warehouse","status":"active"})),
    )
    .await;
    assert_eq!(warehouse.status(), StatusCode::CREATED);
    let warehouse_id =
        json(warehouse).await["id"].as_i64().expect("warehouse id");
    let warehouse_detail = request(
        &app.router,
        "GET",
        &format!("/api/v2/warehouses/{warehouse_id}"),
        None,
    )
    .await;
    assert_eq!(warehouse_detail.status(), StatusCode::OK);
    let warehouse_update = request(
        &app.router,
        "PUT",
        &format!("/api/v2/warehouses/{warehouse_id}"),
        Some(serde_json::json!({"code":"CRUD-WH-1","name":"Updated warehouse","status":"active"})),
    )
    .await;
    assert_eq!(warehouse_update.status(), StatusCode::OK);
    assert_eq!(json(warehouse_update).await["name"], "Updated warehouse");
    let warehouse_list = request(
        &app.router,
        "GET",
        "/api/v2/warehouses?page=1&per_page=10&status=active",
        None,
    )
    .await;
    assert_eq!(warehouse_list.status(), StatusCode::OK);
    assert_eq!(json(warehouse_list).await["pagination"]["total"], 1);
    let warehouse_delete = request(
        &app.router,
        "DELETE",
        &format!("/api/v2/warehouses/{warehouse_id}"),
        None,
    )
    .await;
    assert_eq!(warehouse_delete.status(), StatusCode::NO_CONTENT);

    let customer = request(
        &app.router,
        "POST",
        "/api/v2/customers",
        Some(serde_json::json!({"email":"crud-order@example.test","full_name":"CRUD order","status":"active"})),
    )
    .await;
    assert_eq!(customer.status(), StatusCode::CREATED);
    let customer_id = json(customer).await["id"].as_i64().expect("customer id");
    let address = request(
        &app.router,
        "POST",
        &format!("/api/v2/customers/{customer_id}/addresses"),
        Some(serde_json::json!({"recipient_name":"CRUD order","phone":"0900000000","address_line":"5 Rust Street","city":"Da Nang"})),
    )
    .await;
    assert_eq!(address.status(), StatusCode::CREATED);
    let address_id = json(address).await["id"].as_i64().expect("address id");

    let order_warehouse = request(
        &app.router,
        "POST",
        "/api/v2/warehouses",
        Some(serde_json::json!({"code":"CRUD-WH-2","name":"Order warehouse","status":"active"})),
    )
    .await;
    let order_warehouse_id = json(order_warehouse).await["id"]
        .as_i64()
        .expect("order warehouse id");
    let order = request(
        &app.router,
        "POST",
        "/api/v2/orders",
        Some(serde_json::json!({
            "customer_id":customer_id,
            "warehouse_id":order_warehouse_id,
            "address_id":address_id,
            "items":[{"product_id":product_id,"quantity":1}]
        })),
    )
    .await;
    assert_eq!(order.status(), StatusCode::CREATED);
    let order_id = json(order).await["id"].as_i64().expect("order id");
    let order_detail = request(
        &app.router,
        "GET",
        &format!("/api/v2/orders/{order_id}"),
        None,
    )
    .await;
    assert_eq!(order_detail.status(), StatusCode::OK);
    let order_detail = json(order_detail).await;
    assert_eq!(order_detail["status"], "draft");
    assert_eq!(order_detail["items"][0]["product_id"], product_id);
    let order_list = request(
        &app.router,
        "GET",
        "/api/v2/orders?page=1&per_page=10",
        None,
    )
    .await;
    assert_eq!(order_list.status(), StatusCode::OK);
    assert_eq!(json(order_list).await["pagination"]["total"], 1);

    app.close().await;
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"]
async fn postgres_migrations_are_repeatable_and_enforce_schema_constraints() {
    let app = TestApp::new().await;
    let category_id: i64 = sqlx::query_scalar(
        "INSERT INTO categories (name) VALUES ($1) RETURNING id",
    )
    .bind("Migration survives rerun")
    .fetch_one(&app.pool)
    .await
    .expect("insert category before rerunning migrations");

    db::migrate(&app.pool)
        .await
        .expect("rerunning migrations is safe");
    let persisted: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM categories WHERE id = $1")
            .bind(category_id)
            .fetch_one(&app.pool)
            .await
            .expect("count persisted category");
    assert_eq!(persisted, 1);

    let duplicate = sqlx::query("INSERT INTO categories (name) VALUES ($1)")
        .bind("Migration survives rerun")
        .execute(&app.pool)
        .await
        .expect_err("unique category names are enforced");
    assert_eq!(postgres_error_code(&duplicate), Some("23505".to_owned()));

    let invalid_foreign_key = sqlx::query(
        "INSERT INTO products (category_id, sku, name, price_vnd, status) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(i64::MAX)
    .bind("FK-INVALID")
    .bind("Invalid category reference")
    .bind(1_i64)
    .bind("active")
    .execute(&app.pool)
    .await
    .expect_err("product category foreign key is enforced");
    assert_eq!(
        postgres_error_code(&invalid_foreign_key),
        Some("23503".to_owned())
    );

    let invalid_check =
        sqlx::query("INSERT INTO categories (name) VALUES ($1)")
            .bind(" ")
            .execute(&app.pool)
            .await
            .expect_err("category name checks reject blank values");
    assert_eq!(
        postgres_error_code(&invalid_check),
        Some("23514".to_owned())
    );
    app.close().await;
}

fn postgres_error_code(error: &sqlx::Error) -> Option<String> {
    match error {
        sqlx::Error::Database(error) => {
            error.code().map(|code| code.into_owned())
        }
        _ => None,
    }
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"]
async fn postgres_demo_seed_is_repeatable_and_preserves_relations() {
    let app = TestApp::new().await;
    let summary = catalog_api::v2::seeder::seed_demo_data(&app.pool)
        .await
        .expect("seed PostgreSQL demo data");
    assert_eq!(summary.opening_stock, 25);

    let counts: (i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM categories), (SELECT COUNT(*) FROM brands), (SELECT COUNT(*) FROM tags), (SELECT COUNT(*) FROM products), (SELECT COUNT(*) FROM product_tags), (SELECT COUNT(*) FROM customers), (SELECT COUNT(*) FROM customer_addresses), (SELECT COUNT(*) FROM warehouses), (SELECT COUNT(*) FROM inventory_balances), (SELECT COUNT(*) FROM orders), (SELECT COUNT(*) FROM order_items)",
    )
    .fetch_one(&app.pool)
    .await
    .expect("count seeded records");
    assert_eq!(
        counts,
        (100, 100, 100, 100, 300, 100, 100, 100, 100, 100, 100)
    );

    let ledger_total: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(delta), 0)::BIGINT FROM inventory_movements",
    )
    .fetch_one(&app.pool)
    .await
    .expect("sum movement ledger");
    assert_eq!(ledger_total, 2_500);

    let repeated = catalog_api::v2::seeder::seed_demo_data(&app.pool)
        .await
        .expect("rerun PostgreSQL demo seed");
    assert_eq!(repeated, summary);
    let repeated_counts: (i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM categories), (SELECT COUNT(*) FROM brands), (SELECT COUNT(*) FROM tags), (SELECT COUNT(*) FROM products), (SELECT COUNT(*) FROM product_tags), (SELECT COUNT(*) FROM customers), (SELECT COUNT(*) FROM customer_addresses), (SELECT COUNT(*) FROM warehouses), (SELECT COUNT(*) FROM inventory_balances), (SELECT COUNT(*) FROM orders), (SELECT COUNT(*) FROM order_items)",
    )
    .fetch_one(&app.pool)
    .await
    .expect("count repeat-seeded records");
    assert_eq!(repeated_counts, counts);

    // A user-created order can share all delivery details with a seeded one.
    // Change its line item, remove its seed marker, and ensure a later seed
    // creates its own order instead of attaching sample items to this order.
    let (other_product_id, sku, name, price): (i64, String, String, i64) =
        sqlx::query_as("SELECT id, sku, name, price_vnd FROM products WHERE sku = 'RUST-DEMO-002'")
            .fetch_one(&app.pool)
            .await
            .expect("load another seeded product");
    sqlx::query("DELETE FROM order_items WHERE order_id = $1")
        .bind(summary.order_id)
        .execute(&app.pool)
        .await
        .expect("clear original sample line");
    sqlx::query("INSERT INTO order_items(order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity) VALUES ($1, $2, $3, $4, $5, 2)")
        .bind(summary.order_id)
        .bind(other_product_id)
        .bind(&sku)
        .bind(&name)
        .bind(price)
        .execute(&app.pool)
        .await
        .expect("create different user order line");
    sqlx::query("UPDATE orders SET total_vnd = $1 WHERE id = $2")
        .bind(price * 2)
        .bind(summary.order_id)
        .execute(&app.pool)
        .await
        .expect("update user order total");
    sqlx::query("DELETE FROM demo_seed_orders WHERE seed_key = 'catalog-demo-order-001'")
        .execute(&app.pool)
        .await
        .expect("remove demo ownership marker for regression setup");

    let after_user_order = catalog_api::v2::seeder::seed_demo_data(&app.pool)
        .await
        .expect("seed without modifying a matching user order");
    assert_ne!(after_user_order.order_id, summary.order_id);
    let preserved_item_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM order_items WHERE order_id = $1 AND product_id = $2",
    )
    .bind(summary.order_id)
    .bind(other_product_id)
    .fetch_one(&app.pool)
    .await
    .expect("count preserved user line");
    assert_eq!(preserved_item_count, 1);
    let added_demo_line: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM order_items WHERE order_id = $1 AND product_id = $2",
    )
    .bind(summary.order_id)
    .bind(summary.product_id)
    .fetch_one(&app.pool)
    .await
    .expect("check that sample product was not attached to the user order");
    assert_eq!(added_demo_line, 0);
    let preserved_total: i64 =
        sqlx::query_scalar("SELECT total_vnd FROM orders WHERE id = $1")
            .bind(summary.order_id)
            .fetch_one(&app.pool)
            .await
            .expect("read preserved user order total");
    assert_eq!(preserved_total, price * 2);
    app.close().await;
}

#[tokio::test]
#[ignore = "requires a disposable PostgreSQL database via CATALOG_V2_TEST_DATABASE_URL"]
async fn postgres_concurrent_confirmations_cannot_sell_the_last_unit_twice() {
    let app = TestApp::new().await;
    let category = request(
        &app.router,
        "POST",
        "/api/v2/categories",
        Some(serde_json::json!({"name":"Concurrent order category"})),
    )
    .await;
    let category_id = json(category).await["id"].as_i64().expect("category id");
    let product = request(
        &app.router,
        "POST",
        "/api/v2/products",
        Some(serde_json::json!({
            "category_id":category_id,
            "sku":"V2-RACE-1",
            "name":"Last unit product",
            "price_vnd":100,
            "status":"active"
        })),
    )
    .await;
    let product_id = json(product).await["id"].as_i64().expect("product id");
    let customer = request(
        &app.router,
        "POST",
        "/api/v2/customers",
        Some(serde_json::json!({
            "email":"v2-race@example.test",
            "full_name":"Concurrency Customer",
            "status":"active"
        })),
    )
    .await;
    let customer_id = json(customer).await["id"].as_i64().expect("customer id");
    let address = request(
        &app.router,
        "POST",
        &format!("/api/v2/customers/{customer_id}/addresses"),
        Some(serde_json::json!({
            "recipient_name":"Concurrency Customer",
            "phone":"0900000000",
            "address_line":"4 Rust Street",
            "city":"Da Nang"
        })),
    )
    .await;
    let address_id = json(address).await["id"].as_i64().expect("address id");
    let warehouse = request(
        &app.router,
        "POST",
        "/api/v2/warehouses",
        Some(serde_json::json!({
            "code":"V2-RACE-WH",
            "name":"Concurrency warehouse",
            "status":"active"
        })),
    )
    .await;
    let warehouse_id =
        json(warehouse).await["id"].as_i64().expect("warehouse id");
    let stocked = request(
        &app.router,
        "POST",
        &format!("/api/v2/warehouses/{warehouse_id}/inventory-adjustments"),
        Some(serde_json::json!({
            "product_id":product_id,
            "delta":1,
            "idempotency_key":"v2-race-stock"
        })),
    )
    .await;
    assert_eq!(stocked.status(), StatusCode::CREATED);

    let payload = serde_json::json!({
        "customer_id":customer_id,
        "warehouse_id":warehouse_id,
        "address_id":address_id,
        "items":[{"product_id":product_id,"quantity":1}]
    });
    let order_a =
        request(&app.router, "POST", "/api/v2/orders", Some(payload.clone()))
            .await;
    let order_b =
        request(&app.router, "POST", "/api/v2/orders", Some(payload)).await;
    assert_eq!(order_a.status(), StatusCode::CREATED);
    assert_eq!(order_b.status(), StatusCode::CREATED);
    let order_a_id = json(order_a).await["id"].as_i64().expect("order A id");
    let order_b_id = json(order_b).await["id"].as_i64().expect("order B id");

    let confirm_a_path = format!("/api/v2/orders/{order_a_id}/confirm");
    let confirm_b_path = format!("/api/v2/orders/{order_b_id}/confirm");
    let command = Some(serde_json::json!({}));
    let (confirm_a, confirm_b) = tokio::join!(
        request(&app.router, "POST", &confirm_a_path, command.clone()),
        request(&app.router, "POST", &confirm_b_path, command),
    );
    let statuses = [confirm_a.status(), confirm_b.status()];
    assert!(statuses.contains(&StatusCode::OK));
    assert!(statuses.contains(&StatusCode::CONFLICT));

    let final_balance: i64 = sqlx::query_scalar(
        "SELECT quantity FROM inventory_balances WHERE warehouse_id = $1 AND product_id = $2",
    )
    .bind(warehouse_id)
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .expect("load final stock");
    assert_eq!(final_balance, 0);
    let confirmed_orders: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM orders WHERE status = 'confirmed'",
    )
    .fetch_one(&app.pool)
    .await
    .expect("count confirmed orders");
    assert_eq!(confirmed_orders, 1);
    let confirmation_movements: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory_movements WHERE kind = 'order_confirm'",
    )
    .fetch_one(&app.pool)
    .await
    .expect("count confirmation ledger rows");
    assert_eq!(confirmation_movements, 1);
    app.close().await;
}
