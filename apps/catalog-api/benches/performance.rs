//! In-process API benchmarks over an isolated SQLite database.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request},
};
use catalog_api::{app, db};
use std::{
    error::Error,
    hint::black_box,
    io,
    time::{Duration, Instant},
};
use tempfile::TempDir;
use tokio::runtime::Runtime;
use tower::ServiceExt;

const PRODUCT_FIXTURE_COUNT: i64 = 500;
const SAMPLE_COUNT: usize = 7;

fn main() -> Result<(), Box<dyn Error>> {
    let runtime = Runtime::new()?;
    let (directory, pool, router) = runtime.block_on(prepare_api())?;

    // Cover each API resource group using representative list and detail paths.
    for (name, path, iterations) in [
        ("health", "/health", 500),
        (
            "categories_list",
            "/api/v1/categories?page=1&per_page=100",
            100,
        ),
        ("category_detail", "/api/v1/categories/1", 200),
        (
            "products_list_100",
            "/api/v1/products?page=1&per_page=100",
            50,
        ),
        ("product_detail", "/api/v1/products/1", 200),
        ("product_tags", "/api/v1/products/1/tags", 200),
        ("brands_list", "/api/v1/brands?page=1&per_page=100", 100),
        ("brand_detail", "/api/v1/brands/1", 200),
        ("tags_list", "/api/v1/tags?page=1&per_page=100", 100),
        ("tag_detail", "/api/v1/tags/1", 200),
        (
            "customers_list",
            "/api/v1/customers?page=1&per_page=100",
            100,
        ),
        ("customer_detail", "/api/v1/customers/1", 200),
        (
            "customer_addresses",
            "/api/v1/customers/1/addresses?page=1&per_page=100",
            100,
        ),
        (
            "customer_address_detail",
            "/api/v1/customers/1/addresses/1",
            200,
        ),
        (
            "warehouses_list",
            "/api/v1/warehouses?page=1&per_page=100",
            100,
        ),
        ("warehouse_detail", "/api/v1/warehouses/1", 200),
        (
            "inventory_balances",
            "/api/v1/warehouses/1/inventory?page=1&per_page=100",
            100,
        ),
        (
            "inventory_movements",
            "/api/v1/warehouses/1/movements?page=1&per_page=100",
            100,
        ),
        ("orders_list", "/api/v1/orders?page=1&per_page=100", 100),
        ("order_detail", "/api/v1/orders/1", 200),
        ("learning_chapters", "/api/v1/learning/chapters", 200),
        (
            "learning_chapter_source",
            "/api/v1/learning/chapters/17/source",
            100,
        ),
    ] {
        measure_route(&runtime, &router, name, Method::GET, path, iterations)?;
    }
    measure_route(
        &runtime,
        &router,
        "rust_chapter_17",
        Method::POST,
        "/api/v1/learning/chapters/17/run",
        200,
    )?;

    runtime.block_on(pool.close());
    drop(router);
    drop(directory);
    Ok(())
}

/// Create benchmark-only schema and rows; fixture work is outside timed sections.
async fn prepare_api()
-> Result<(TempDir, sqlx::SqlitePool, Router), Box<dyn Error>> {
    let directory = tempfile::tempdir()?;
    let pool = db::connect(&directory.path().join("catalog-bench.db")).await?;
    db::migrate(&pool).await?;

    let mut transaction = pool.begin().await?;
    let category_id: i64 = sqlx::query_scalar(
        "INSERT INTO categories(name, description) VALUES ('Benchmark', NULL) RETURNING id",
    )
    .fetch_one(&mut *transaction)
    .await?;
    let brand_id: i64 = sqlx::query_scalar(
        "INSERT INTO brands(name) VALUES ('Benchmark brand') RETURNING id",
    )
    .fetch_one(&mut *transaction)
    .await?;
    let tag_id: i64 = sqlx::query_scalar(
        "INSERT INTO tags(name) VALUES ('benchmark') RETURNING id",
    )
    .fetch_one(&mut *transaction)
    .await?;
    let customer_id: i64 = sqlx::query_scalar(
        "INSERT INTO customers(email, full_name, status) VALUES ('bench@example.test', 'Benchmark Customer', 'active') RETURNING id",
    )
    .fetch_one(&mut *transaction)
    .await?;
    sqlx::query(
        "INSERT INTO customer_addresses(customer_id, recipient_name, phone, address_line, city) VALUES (?, 'Benchmark Customer', '+84000000000', '1 Benchmark Street', 'Ho Chi Minh City')",
    )
    .bind(customer_id)
    .execute(&mut *transaction)
    .await?;
    let warehouse_id: i64 = sqlx::query_scalar(
        "INSERT INTO warehouses(code, name, status) VALUES ('BENCH-01', 'Benchmark Warehouse', 'active') RETURNING id",
    )
    .fetch_one(&mut *transaction)
    .await?;
    for product_number in 1..=PRODUCT_FIXTURE_COUNT {
        let product_id: i64 = sqlx::query_scalar(
            "INSERT INTO products(category_id, brand_id, sku, name, price_vnd, status) VALUES (?, ?, ?, ?, ?, 'active') RETURNING id",
        )
        .bind(category_id)
        .bind(brand_id)
        .bind(format!("BENCH-{product_number:04}"))
        .bind(format!("Benchmark product {product_number:04}"))
        .bind(product_number * 1_000)
        .fetch_one(&mut *transaction)
        .await?;
        if product_number == 1 {
            sqlx::query(
                "INSERT INTO product_tags(product_id, tag_id) VALUES (?, ?)",
            )
            .bind(product_id)
            .bind(tag_id)
            .execute(&mut *transaction)
            .await?;
            sqlx::query(
                "INSERT INTO inventory_balances(warehouse_id, product_id, quantity) VALUES (?, ?, 100)",
            )
            .bind(warehouse_id)
            .bind(product_id)
            .execute(&mut *transaction)
            .await?;
            sqlx::query(
                "INSERT INTO inventory_movements(warehouse_id, product_id, kind, delta, idempotency_key) VALUES (?, ?, 'adjustment', 100, 'bench-seed')",
            )
            .bind(warehouse_id)
            .bind(product_id)
            .execute(&mut *transaction)
            .await?;
            let order_id: i64 = sqlx::query_scalar(
                "INSERT INTO orders(customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city) VALUES (?, ?, 'draft', 1000, 'Benchmark Customer', '+84000000000', '1 Benchmark Street', 'Ho Chi Minh City') RETURNING id",
            )
            .bind(customer_id)
            .bind(warehouse_id)
            .fetch_one(&mut *transaction)
            .await?;
            sqlx::query(
                "INSERT INTO order_items(order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity) VALUES (?, ?, 'BENCH-0001', 'Benchmark product 0001', 1000, 1)",
            )
            .bind(order_id)
            .bind(product_id)
            .execute(&mut *transaction)
            .await?;
        }
    }
    transaction.commit().await?;

    let router = app(pool.clone())?;
    Ok((directory, pool, router))
}

/// Measure a route through Axum, SQLx, SQLite, and JSON serialization without TCP.
fn measure_route(
    runtime: &Runtime,
    router: &Router,
    name: &str,
    method: Method,
    path: &str,
    iterations: u32,
) -> Result<(), Box<dyn Error>> {
    for _ in 0..5 {
        black_box(runtime.block_on(request(router, method.clone(), path))?);
    }

    let mut samples = Vec::with_capacity(SAMPLE_COUNT);
    for _ in 0..SAMPLE_COUNT {
        let start = Instant::now();
        for _ in 0..iterations {
            black_box(runtime.block_on(request(
                router,
                method.clone(),
                path,
            ))?);
        }
        samples.push(start.elapsed() / iterations);
    }
    samples.sort_unstable();
    let median: Duration = samples[SAMPLE_COUNT / 2];
    println!(
        "{name}: {:.2} us/request",
        median.as_secs_f64() * 1_000_000.0
    );
    Ok(())
}

async fn request(
    router: &Router,
    method: Method,
    path: &str,
) -> Result<usize, Box<dyn Error>> {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::empty())?;
    let response = router.clone().oneshot(request).await?;
    if !response.status().is_success() {
        return Err(io::Error::other(format!(
            "{path} returned {}",
            response.status()
        ))
        .into());
    }
    let body = to_bytes(response.into_body(), 2 * 1024 * 1024).await?;
    Ok(body.len())
}
