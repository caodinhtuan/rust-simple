use axum::Router;
use catalog_api::{app_with_cors_origin, db};
use sqlx::SqlitePool;
use tempfile::TempDir;

pub struct TestApp {
    pub router: Router,
    pub pool: SqlitePool,
    directory: TempDir,
}

impl TestApp {
    pub async fn new() -> Self {
        let directory = tempfile::tempdir().expect("temp directory");
        let pool = db::connect(&directory.path().join("test.db"))
            .await
            .expect("connect");
        db::migrate(&pool).await.expect("migrate test database");
        Self {
            router: app_with_cors_origin(
                pool.clone(),
                axum::http::HeaderValue::from_static("http://127.0.0.1:8080"),
            ),
            pool,
            directory,
        }
    }

    pub async fn close(self) {
        self.pool.close().await;
        drop(self.router);
        drop(self.directory);
    }
}
