use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use serde_json::{Value, json};
use tower::ServiceExt;

async fn request(
    router: &Router,
    method: &str,
    path: &str,
    body: Value,
) -> (u16, Value) {
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(path)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
#[ignore = "requires disposable CATALOG_V2_TEST_DATABASE_URL"]
async fn same_ids_are_routed_to_independent_databases() {
    use catalog_api::{v1, v2};
    let dir = tempfile::tempdir().unwrap();
    let sqlite = v1::db::connect(&dir.path().join("dual.sqlite"))
        .await
        .unwrap();
    v1::db::migrate(&sqlite).await.unwrap();
    let url = std::env::var("CATALOG_V2_TEST_DATABASE_URL")
        .expect("disposable PostgreSQL URL required");
    let config = v2::config::Config::from_values(
        "127.0.0.1:4000",
        &url,
        "http://127.0.0.1:8080",
    )
    .unwrap();
    let admin = sqlx::PgPool::connect(&config.database_url).await.unwrap();
    let schema = format!("catalog_dual_{}", std::process::id());
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(&admin)
        .await
        .unwrap();
    let pg = v2::db::connect(&config.database_url, &schema)
        .await
        .unwrap();
    v2::db::migrate(&pg).await.unwrap();
    let origin = axum::http::HeaderValue::from_static("http://127.0.0.1:8080");
    let router = v1::routes::version_router(sqlite.clone(), origin.clone())
        .merge(v2::app::version_router(pg.clone(), origin))
        .merge(catalog_api::runtime::capabilities(vec![
            catalog_api::runtime::Version {
                version: "v1",
                engine: "SQLite",
                prefix: "/api/v1",
            },
            catalog_api::runtime::Version {
                version: "v2",
                engine: "PostgreSQL",
                prefix: "/api/v2",
            },
        ]))
        .fallback(|| async { catalog_api::AppError::RouteNotFound });
    // Collect assertions before cleanup so a failed assertion does not leave a schema.
    let one = request(
        &router,
        "POST",
        "/api/v1/categories",
        json!({"name":"only sqlite"}),
    )
    .await;
    let two = request(
        &router,
        "POST",
        "/api/v2/categories",
        json!({"name":"only postgres"}),
    )
    .await;
    let sqlite_read =
        request(&router, "GET", "/api/v1/categories/1", Value::Null).await;
    let pg_read =
        request(&router, "GET", "/api/v2/categories/1", Value::Null).await;
    let updated = request(
        &router,
        "PUT",
        "/api/v1/categories/1",
        json!({"name":"sqlite updated"}),
    )
    .await;
    let pg_after =
        request(&router, "GET", "/api/v2/categories/1", Value::Null).await;
    let deleted =
        request(&router, "DELETE", "/api/v2/categories/1", Value::Null).await;
    let sqlite_after =
        request(&router, "GET", "/api/v1/categories/1", Value::Null).await;
    let unknown =
        request(&router, "GET", "/api/v3/categories", Value::Null).await;
    let caps = request(&router, "GET", "/api/versions", Value::Null).await;
    let docs =
        request(&router, "GET", "/api-docs/v2/openapi.json", Value::Null).await;
    drop(router);
    sqlite.close().await;
    pg.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
        .execute(&admin)
        .await
        .unwrap();
    admin.close().await;
    assert_eq!(one.0, 201);
    assert_eq!(two.0, 201);
    assert_eq!(one.1["id"], two.1["id"]);
    assert_eq!(sqlite_read.1["name"], "only sqlite");
    assert_eq!(pg_read.1["name"], "only postgres");
    assert_eq!(updated.0, 200);
    assert_eq!(pg_after.1["name"], "only postgres");
    assert_eq!(deleted.0, 204);
    assert_eq!(sqlite_after.1["name"], "sqlite updated");
    assert_eq!(unknown.0, 404);
    assert_eq!(caps.1["versions"].as_array().unwrap().len(), 2);
    assert!(docs.1["paths"]["/api/v2/categories"].is_object());
    assert!(docs.1["paths"]["/api/v1/categories"].is_null());
}
