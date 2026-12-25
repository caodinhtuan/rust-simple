//! SQL Product, không phụ thuộc HTTP. `&SqlitePool` mượn shared pool handle;
//! QueryBuilder bind filter values thay vì nối input vào câu SQL.

use super::model::{
    ProductRow, ProductStatus, ProductTagRow, ValidatedProduct,
};
use crate::pagination::Pagination;
use crate::v1::product_reads::add_filters as add_product_filters;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

pub async fn create(
    pool: &SqlitePool,
    input: ValidatedProduct,
) -> Result<ProductRow, sqlx::Error> {
    sqlx::query_as::<_, ProductRow>(
        "INSERT INTO products(category_id, brand_id, sku, name, price_vnd, status) \
        VALUES (?, ?, ?, ?, ?, ?) \
        RETURNING id, category_id, brand_id, sku, name, price_vnd, status, created_at, updated_at",
    )
    .bind(input.category_id)
    .bind(input.brand_id)
    .bind(input.sku)
    .bind(input.name)
    .bind(input.price_vnd)
    .bind(input.status.as_str())
    .fetch_one(pool)
    .await
}

pub async fn find_by_id(
    pool: &SqlitePool,
    identifier: i64,
) -> Result<Option<ProductRow>, sqlx::Error> {
    sqlx::query_as::<_, ProductRow>(
        "SELECT id, category_id, brand_id, sku, name, price_vnd, status, created_at, updated_at \
        FROM products \
        WHERE id = ?",
    )
    .bind(identifier)
    .fetch_optional(pool)
    .await
}

pub async fn tags_for_products(
    pool: &SqlitePool,
    product_ids: &[i64],
) -> Result<Vec<ProductTagRow>, sqlx::Error> {
    if product_ids.is_empty() {
        return Ok(Vec::new());
    }

    let mut query = QueryBuilder::<Sqlite>::new(
        "SELECT product_tags.product_id, tags.id, tags.name \
        FROM product_tags JOIN tags ON tags.id = product_tags.tag_id \
        WHERE product_tags.product_id IN (",
    );
    let mut separated = query.separated(", ");
    for product_id in product_ids {
        separated.push_bind(product_id);
    }
    separated.push_unseparated(
        ") ORDER BY product_tags.product_id ASC, tags.id ASC",
    );
    query
        .build_query_as::<ProductTagRow>()
        .fetch_all(pool)
        .await
}

pub async fn list(
    pool: &SqlitePool,
    pagination: &Pagination,
    search: Option<&str>,
    category_id: Option<i64>,
    status: Option<ProductStatus>,
) -> Result<(Vec<ProductRow>, i64), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let mut count_query = QueryBuilder::<Sqlite>::new(
        "SELECT COUNT(*) FROM products WHERE 1 = 1",
    );
    add_product_filters(&mut count_query, search, category_id, status);
    let total = count_query
        .build_query_scalar::<i64>()
        .fetch_one(&mut *transaction)
        .await?;

    let mut rows_query = QueryBuilder::<Sqlite>::new(
        "SELECT id, category_id, brand_id, sku, name, price_vnd, status, created_at, updated_at \
            FROM products \
            WHERE 1 = 1",
    );
    add_product_filters(&mut rows_query, search, category_id, status);
    let rows = rows_query
        .push(" ORDER BY id ASC LIMIT ")
        .push_bind(i64::from(pagination.per_page))
        .push(" OFFSET ")
        .push_bind(pagination.offset())
        .build_query_as::<ProductRow>()
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok((rows, total))
}

pub async fn update(
    pool: &SqlitePool,
    identifier: i64,
    input: ValidatedProduct,
) -> Result<Option<ProductRow>, sqlx::Error> {
    sqlx::query_as::<_, ProductRow>(
        "UPDATE products \
            SET category_id = ?, brand_id = ?, sku = ?, name = ?, price_vnd = ?, status = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
            WHERE id = ? RETURNING id, category_id, brand_id, sku, name, price_vnd, status, created_at, updated_at",
    )
    .bind(input.category_id)
    .bind(input.brand_id)
    .bind(input.sku)
    .bind(input.name)
    .bind(input.price_vnd)
    .bind(input.status.as_str())
    .bind(identifier)
    .fetch_optional(pool)
    .await
}

pub async fn delete(
    pool: &SqlitePool,
    identifier: i64,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM products WHERE id = ?")
        .bind(identifier)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() == 1)
}
