use super::support::api;
use crate::CatalogWebWorld;
use serde_json::json;

pub async fn catalog(world: &mut CatalogWebWorld) {
    world.fixtures.category = api(
        world,
        "POST",
        "/api/v1/categories",
        json!({"name":world.name("category"),"description":null}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    world.fixtures.other_category = api(
        world,
        "POST",
        "/api/v1/categories",
        json!({"name":world.name("other-category"),"description":null}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    world.fixtures.brand = api(
        world,
        "POST",
        "/api/v1/brands",
        json!({"name":world.name("brand")}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    world.fixtures.tag = api(
        world,
        "POST",
        "/api/v1/tags",
        json!({"name":world.name("tag")}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
}

pub async fn product(
    world: &CatalogWebWorld,
    kind: &str,
    category: i64,
    status: &str,
) -> i64 {
    api(
        world,
        "POST",
        "/api/v1/products",
        json!({
            "name": world.name(kind),
            "sku": format!("BDD-{}-{}", &kind[..3], world.token),
            "category_id": category,
            "brand_id": world.fixtures.brand,
            "price_vnd": 125_000,
            "status": status,
        }),
    )
    .await["id"]
        .as_i64()
        .unwrap()
}

pub async fn order(world: &mut CatalogWebWorld) {
    catalog(world).await;
    world.fixtures.product =
        product(world, "order-product", world.fixtures.category, "active")
            .await;
    world.fixtures.customer = api(
        world,
        "POST",
        "/api/v1/customers",
        json!({
            "email": format!("{}@example.test", world.token),
            "full_name": world.name("customer"),
            "status": "active",
        }),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    world.fixtures.address = api(
        world,
        "POST",
        &format!("/api/v1/customers/{}/addresses", world.fixtures.customer),
        json!({
            "recipient_name": world.name("customer"),
            "phone": "0901234567",
            "address_line": world.name("street"),
            "city": "Ho Chi Minh City",
        }),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    world.fixtures.warehouse = api(
        world,
        "POST",
        "/api/v1/warehouses",
        json!({
            "code": format!("BDD-{}", world.token),
            "name": world.name("warehouse"),
            "status": "active",
        }),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    api(
        world,
        "POST",
        &format!(
            "/api/v1/warehouses/{}/inventory-adjustments",
            world.fixtures.warehouse
        ),
        json!({
            "product_id": world.fixtures.product,
            "delta": 10,
            "idempotency_key": world.name("stock"),
        }),
    )
    .await;
}
