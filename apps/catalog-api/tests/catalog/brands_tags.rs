use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::TestApp;

async fn request(
    router: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> Response {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    router
        .clone()
        .oneshot(builder.body(body).expect("request"))
        .await
        .expect("response")
}

async fn json_body(response: Response) -> Value {
    let bytes = to_bytes(response.into_body(), 16 * 1024)
        .await
        .expect("response body");
    serde_json::from_slice(&bytes).expect("JSON body")
}

async fn create_category(router: &Router) -> i64 {
    let response = request(
        router,
        "POST",
        "/api/v1/categories",
        Some(json!({"name":"Tools"})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    json_body(response).await["id"]
        .as_i64()
        .expect("category id")
}

async fn create_product(router: &Router, category_id: i64) -> i64 {
    let response = request(router, "POST", "/api/v1/products", Some(json!({
        "category_id": category_id, "sku":"TAG-001", "name":"Hammer", "price_vnd":100, "status":"active"
    }))).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    json_body(response).await["id"]
        .as_i64()
        .expect("product id")
}

#[tokio::test]
async fn migration_adds_brand_and_tag_schema_without_losing_existing_products()
{
    let app = TestApp::new().await;
    let category_id = create_category(&app.router).await;
    let product_id = create_product(&app.router, category_id).await;

    let brand_column: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM pragma_table_info('products') WHERE name = 'brand_id'",
    )
    .fetch_one(&app.pool)
    .await
    .expect("brand column");
    let old_product: (Option<i64>, String) =
        sqlx::query_as("SELECT brand_id, sku FROM products WHERE id = ?")
            .bind(product_id)
            .fetch_one(&app.pool)
            .await
            .expect("old product remains");
    let new_tables: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN ('brands', 'tags', 'product_tags')")
        .fetch_one(&app.pool).await.expect("new tables");
    assert_eq!(brand_column, 1);
    assert_eq!(old_product, (None, "TAG-001".to_owned()));
    assert_eq!(new_tables, 3);
    app.close().await;
}

#[tokio::test]
async fn brand_and_tag_crud_normalize_names_and_enforce_product_delete_policy()
{
    let app = TestApp::new().await;
    let category_id = create_category(&app.router).await;
    let brand = request(
        &app.router,
        "POST",
        "/api/v1/brands",
        Some(json!({"name":"  Acme  "})),
    )
    .await;
    assert_eq!(brand.status(), StatusCode::CREATED);
    let brand = json_body(brand).await;
    assert_eq!(brand["name"], "Acme");
    let brand_id = brand["id"].as_i64().unwrap();
    let duplicate = request(
        &app.router,
        "POST",
        "/api/v1/brands",
        Some(json!({"name":"acme"})),
    )
    .await;
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);

    let invalid_brand = request(
        &app.router,
        "POST",
        "/api/v1/products",
        Some(json!({
            "category_id": category_id,
            "brand_id": 999999,
            "sku": "NO-BRAND",
            "name": "Invalid brand",
            "price_vnd": 100,
            "status": "active"
        })),
    )
    .await;
    assert_eq!(invalid_brand.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        json_body(invalid_brand).await["error"]["fields"]["brand_id"]
            .is_string()
    );

    let invalid_category_with_brand = request(
        &app.router,
        "POST",
        "/api/v1/products",
        Some(json!({
            "category_id":999999,"brand_id":brand_id,"sku":"BAD-CATEGORY-001",
            "name":"Invalid category","price_vnd":100,"status":"active"
        })),
    )
    .await;
    assert_eq!(
        invalid_category_with_brand.status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let invalid_category_body = json_body(invalid_category_with_brand).await;
    assert!(
        invalid_category_body["error"]["fields"]["category_id"].is_string()
    );

    let tag = request(
        &app.router,
        "POST",
        "/api/v1/tags",
        Some(json!({"name":"  Heavy Duty "})),
    )
    .await;
    assert_eq!(tag.status(), StatusCode::CREATED);
    let tag = json_body(tag).await;
    assert_eq!(tag["name"], "Heavy Duty");
    let duplicate_tag = request(
        &app.router,
        "POST",
        "/api/v1/tags",
        Some(json!({"name":"heavy duty"})),
    )
    .await;
    assert_eq!(duplicate_tag.status(), StatusCode::CONFLICT);

    let loaded = request(
        &app.router,
        "GET",
        &format!("/api/v1/brands/{brand_id}"),
        None,
    )
    .await;
    assert_eq!(loaded.status(), StatusCode::OK);
    assert_eq!(json_body(loaded).await["name"], "Acme");
    let updated = request(
        &app.router,
        "PUT",
        &format!("/api/v1/brands/{brand_id}"),
        Some(json!({"name":"Acme Tools"})),
    )
    .await;
    assert_eq!(updated.status(), StatusCode::OK);
    assert_eq!(json_body(updated).await["name"], "Acme Tools");
    let listed = request(&app.router, "GET", "/api/v1/brands", None).await;
    assert_eq!(listed.status(), StatusCode::OK);
    assert_eq!(json_body(listed).await["data"].as_array().unwrap().len(), 1);

    let product_id = create_product(&app.router, category_id).await;
    let linked_product = request(&app.router, "PUT", &format!("/api/v1/products/{product_id}"), Some(json!({
        "category_id":category_id,"brand_id":brand_id,"sku":"TAG-001","name":"Hammer","price_vnd":100,"status":"active"
    }))).await;
    assert_eq!(linked_product.status(), StatusCode::OK);
    assert_eq!(json_body(linked_product).await["brand_id"], brand_id);
    let tag_id = tag["id"].as_i64().unwrap();
    let attach_tag = request(
        &app.router,
        "PUT",
        &format!("/api/v1/products/{product_id}/tags"),
        Some(json!({"tag_ids":[tag_id]})),
    )
    .await;
    assert_eq!(attach_tag.status(), StatusCode::OK);
    let delete_brand = request(
        &app.router,
        "DELETE",
        &format!("/api/v1/brands/{brand_id}"),
        None,
    )
    .await;
    assert_eq!(delete_brand.status(), StatusCode::CONFLICT);
    let delete_tag = request(
        &app.router,
        "DELETE",
        &format!("/api/v1/tags/{tag_id}"),
        None,
    )
    .await;
    assert_eq!(delete_tag.status(), StatusCode::NO_CONTENT);
    let product_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM products WHERE id = ?")
            .bind(product_id)
            .fetch_one(&app.pool)
            .await
            .expect("product remains");
    assert_eq!(product_count, 1);
    let remaining_links: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM product_tags WHERE product_id = ?",
    )
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .expect("tag link cascades independently");
    assert_eq!(remaining_links, 0);
    app.close().await;
}

#[tokio::test]
async fn product_tags_replace_atomically_sort_and_clear() {
    let app = TestApp::new().await;
    let category_id = create_category(&app.router).await;
    let product_id = create_product(&app.router, category_id).await;
    let mut tag_ids = Vec::new();
    for name in ["Metal", "Workshop"] {
        let response = request(
            &app.router,
            "POST",
            "/api/v1/tags",
            Some(json!({"name":name})),
        )
        .await;
        assert_eq!(response.status(), StatusCode::CREATED);
        tag_ids.push(json_body(response).await["id"].as_i64().unwrap());
    }
    tag_ids.reverse();
    let uri = format!("/api/v1/products/{product_id}/tags");
    let attached =
        request(&app.router, "PUT", &uri, Some(json!({"tag_ids":tag_ids})))
            .await;
    assert_eq!(attached.status(), StatusCode::OK);
    let body = json_body(attached).await;
    assert!(body[0]["id"].as_i64().unwrap() < body[1]["id"].as_i64().unwrap());

    let before: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM product_tags WHERE product_id = ?",
    )
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .expect("links before invalid replace");
    let invalid = request(
        &app.router,
        "PUT",
        &uri,
        Some(json!({"tag_ids":[tag_ids[0],999999]})),
    )
    .await;
    assert_eq!(invalid.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let after: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM product_tags WHERE product_id = ?",
    )
    .bind(product_id)
    .fetch_one(&app.pool)
    .await
    .expect("links after invalid replace");
    assert_eq!(before, after);

    let cleared =
        request(&app.router, "PUT", &uri, Some(json!({"tag_ids":[]}))).await;
    assert_eq!(cleared.status(), StatusCode::OK);
    assert_eq!(json_body(cleared).await, json!([]));
    app.close().await;
}
