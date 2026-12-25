use std::{net::SocketAddr, time::Duration};

use catalog_api::{app_with_cors_origin, db, server};
use sqlx::SqlitePool;
use tempfile::TempDir;
use tokio::sync::oneshot;

async fn count_categories(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM categories")
        .fetch_one(pool)
        .await
        .expect("category count")
}

#[tokio::test]
async fn server_shutdown_finishes_and_database_survives_reopen() {
    let directory = TempDir::new().expect("temporary directory");
    let database_path = directory.path().join("lifecycle.db");
    let pool = db::connect(&database_path).await.expect("connect database");
    db::migrate(&pool).await.expect("run migrations");
    sqlx::query("INSERT INTO categories(name) VALUES ('Persisted')")
        .execute(&pool)
        .await
        .expect("insert persistent row");

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind ephemeral port");
    let address: SocketAddr = listener.local_addr().expect("listener address");
    assert_ne!(address.port(), 0);
    let (shutdown_sender, shutdown_receiver) = oneshot::channel();
    let router = app_with_cors_origin(
        pool.clone(),
        axum::http::HeaderValue::from_static("http://127.0.0.1:8080"),
    );
    let server_task =
        tokio::spawn(server::serve(listener, router, async move {
            let _ = shutdown_receiver.await;
        }));
    tokio::task::yield_now().await;
    shutdown_sender.send(()).expect("send shutdown signal");
    tokio::time::timeout(Duration::from_secs(2), server_task)
        .await
        .expect("server should stop promptly")
        .expect("server task should not panic")
        .expect("server should shut down cleanly");

    pool.close().await;
    drop(pool);
    let reopened_pool =
        db::connect(&database_path).await.expect("reopen database");
    assert_eq!(count_categories(&reopened_pool).await, 1);
    reopened_pool.close().await;
}
