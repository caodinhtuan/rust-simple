//! PostgreSQL persistence for products and their tag associations.

use super::model::{ProductRow, ProductTagRow};
use crate::v2::product_reads::add_filters;
use crate::{
    pagination::Pagination,
    shared::domain::products::{ProductStatus, ValidatedProduct},
};
use sqlx::{PgPool, Postgres, QueryBuilder};

pub async fn references_exist(
    pool: &PgPool,
    category_id: i64,
    brand_id: Option<i64>,
) -> Result<(bool, bool), sqlx::Error> {
    let category_exists = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM categories WHERE id = $1)",
    )
    .bind(category_id)
    .fetch_one(pool)
    .await?;
    let brand_exists = if let Some(brand_id) = brand_id {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM brands WHERE id = $1)",
        )
        .bind(brand_id)
        .fetch_one(pool)
        .await?
    } else {
        true
    };
    Ok((category_exists, brand_exists))
}

pub async fn create(
    pool: &PgPool,
    input: ValidatedProduct,
) -> Result<ProductRow, sqlx::Error> {
    sqlx::query_as::<_, ProductRow>(
        "INSERT INTO products(category_id, brand_id, sku, name, price_vnd, status) \
            VALUES ($1, $2, $3, $4, $5, $6) \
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
    pool: &PgPool,
    id: i64,
) -> Result<Option<ProductRow>, sqlx::Error> {
    sqlx::query_as::<_, ProductRow>(
        "SELECT id, category_id, brand_id, sku, name, price_vnd, status, created_at, updated_at \
            FROM products \
            WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn tags_for_products(
    pool: &PgPool,
    product_ids: &[i64],
) -> Result<Vec<ProductTagRow>, sqlx::Error> {
    if product_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut query = QueryBuilder::<Postgres>::new(
        "SELECT product_tags.product_id, tags.id, tags.name \
            FROM product_tags \
            JOIN tags ON tags.id = product_tags.tag_id \
            WHERE product_tags.product_id IN (",
    );
    let mut separated = query.separated(", ");
    for id in product_ids {
        separated.push_bind(id);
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
    pool: &PgPool,
    pagination: &Pagination,
    search: Option<&str>,
    category_id: Option<i64>,
    status: Option<ProductStatus>,
) -> Result<(Vec<ProductRow>, i64), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *transaction)
        .await?;
    let mut count_query = QueryBuilder::<Postgres>::new(
        "SELECT COUNT(*) FROM products WHERE TRUE",
    );
    add_filters(&mut count_query, search, category_id, status);
    let total = count_query
        .build_query_scalar::<i64>()
        .fetch_one(&mut *transaction)
        .await?;

    let mut rows_query = QueryBuilder::<Postgres>::new(
        "SELECT id, category_id, brand_id, sku, name, price_vnd, status, created_at, updated_at \
            FROM products \
            WHERE TRUE",
    );
    add_filters(&mut rows_query, search, category_id, status);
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
    pool: &PgPool,
    id: i64,
    input: ValidatedProduct,
) -> Result<Option<ProductRow>, sqlx::Error> {
    sqlx::query_as::<_, ProductRow>(
        "UPDATE products \
                SET category_id=$1, \
                brand_id=$2, \
                sku=$3, \
                name=$4, \
                price_vnd=$5, \
                status=$6, \
                updated_at=to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
             WHERE id=$7 \
             RETURNING id, category_id, brand_id, sku, name, price_vnd, status, created_at, updated_at",
    )
    .bind(input.category_id)
    .bind(input.brand_id)
    .bind(input.sku)
    .bind(input.name)
    .bind(input.price_vnd)
    .bind(input.status.as_str())
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn delete(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM products WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() == 1)
}
