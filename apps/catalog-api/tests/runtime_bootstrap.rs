use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use catalog_api::v2::config::Config;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::ffi::OsString;
use tower::ServiceExt;

struct EnvironmentRestore(Vec<(&'static str, Option<OsString>)>);

impl EnvironmentRestore {
    fn set(values: &[(&'static str, &str)]) -> Self {
        let saved = values
            .iter()
            .map(|(key, _)| (*key, std::env::var_os(key)))
            .collect();
        for (key, value) in values {
            // This integration test runs in its own process and is the only
            // test in this binary, so the process environment is isolated.
            unsafe { std::env::set_var(key, value) };
        }
        Self(saved)
    }
}

impl Drop for EnvironmentRestore {
    fn drop(&mut self) {
        for (key, value) in self.0.drain(..) {
            if let Some(value) = value {
                unsafe { std::env::set_var(key, value) };
            } else {
                unsafe { std::env::remove_var(key) };
            }
        }
    }
}

async fn create_schema(pool: &PgPool, schema: &str) {
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
        .execute(pool)
        .await
        .expect("create isolated runtime schema");
}

async fn drop_schema(pool: &PgPool, schema: &str) {
    sqlx::query(sqlx::AssertSqlSafe(format!("DROP SCHEMA {schema} CASCADE")))
        .execute(pool)
        .await
        .expect("drop isolated runtime schema");
}

#[tokio::test]
#[ignore = "requires the disposable PostgreSQL database configured by coverage runner"]
async fn initializes_both_backends_and_serves_capabilities() {
    let database_url = std::env::var("CATALOG_V2_TEST_DATABASE_URL")
        .expect("coverage runner provides a disposable PostgreSQL URL");
    let config = Config::from_values(
        "127.0.0.1:0",
        &database_url,
        "http://127.0.0.1:8080",
    )
    .expect("valid PostgreSQL test URL");
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect(&config.database_url)
        .await
        .expect("connect to disposable PostgreSQL");
    let schema = format!("runtime_test_{}", std::process::id());
    create_schema(&admin, &schema).await;

    let sqlite =
        tempfile::tempdir().expect("create temporary SQLite directory");
    let sqlite_url =
        format!("sqlite://{}", sqlite.path().join("runtime.db").display());
    let environment = EnvironmentRestore::set(&[
        ("API_ENABLED_VERSIONS", "v1,v2"),
        ("BIND_ADDR", "127.0.0.1:0"),
        ("CORS_ALLOWED_ORIGIN", "http://127.0.0.1:8080"),
        ("DATABASE_URL_V1", &sqlite_url),
        ("DATABASE_URL_V2", &config.database_url),
        ("DATABASE_SCHEMA_V2", &schema),
    ]);

    let app = match catalog_api::runtime::initialize().await {
        Ok(app) => app,
        Err(error) => {
            drop(environment);
            drop_schema(&admin, &schema).await;
            admin.close().await;
            panic!("initialize dual API runtime: {error}");
        }
    };
    let status = app
        .router
        .clone()
        .oneshot(Request::get("/api/versions").body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status();
    let resolved = app
        .router
        .clone()
        .oneshot(
            Request::get("/api/versions/resolve?requested=v3")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let resolved_status = resolved.status();
    let resolved_body = to_bytes(resolved.into_body(), 1024).await.unwrap();
    let mut readiness = Vec::new();
    for path in ["/api/v1/health", "/api/v2/health"] {
        let response = app
            .router
            .clone()
            .oneshot(
                Request::get(path)
                    .header("origin", "http://127.0.0.1:8080")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        readiness.push((
            response.status(),
            response
                .headers()
                .get("access-control-allow-origin")
                .cloned(),
        ));
    }

    app.close().await;
    drop(app);

    let disabled_environment = EnvironmentRestore::set(&[
        ("API_ENABLED_VERSIONS", "v1"),
        ("DATABASE_URL_V2", "invalid-unused-postgres-config"),
    ]);
    let sqlite_only = catalog_api::runtime::initialize().await;
    let mut disabled_statuses = Vec::new();
    if let Ok(app) = &sqlite_only {
        for path in ["/api/v2/categories", "/api/v2/health", "/docs/v2/"] {
            let response = app
                .router
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            disabled_statuses.push(response.status());
        }
        app.close().await;
    }
    drop(disabled_environment);
    drop(environment);
    drop_schema(&admin, &schema).await;
    admin.close().await;

    assert_eq!(status, StatusCode::OK);
    assert!(sqlite_only.is_ok(), "disabled v2 must not load its config");
    assert_eq!(disabled_statuses, vec![StatusCode::NOT_FOUND; 3]);
    assert_eq!(resolved_status, StatusCode::OK);
    for (status, origin) in readiness {
        assert_eq!(status, StatusCode::OK);
        assert_eq!(origin.unwrap(), "http://127.0.0.1:8080");
    }
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&resolved_body).unwrap(),
        serde_json::json!({"requested": "v3", "effective": "v2", "prefix": "/api/v2"}),
    );
}
