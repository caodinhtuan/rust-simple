//! PostgreSQL queries for the v2 category API.

use super::model::CategoryRow;
use crate::{
    pagination::{Pagination, escape_like_pattern},
    shared::domain::categories::ValidatedCategory,
};
use sqlx::{PgPool, Postgres, QueryBuilder};

pub async fn create(
    pool: &PgPool,
    input: ValidatedCategory,
) -> Result<CategoryRow, sqlx::Error> {
    sqlx::query_as::<_, CategoryRow>(
        "INSERT INTO categories(name, description) \
        VALUES ($1, $2) \
        RETURNING id, name, description, created_at, updated_at",
    )
    .bind(input.name)
    .bind(input.description)
    .fetch_one(pool)
    .await
}

pub async fn find_by_id(
    pool: &PgPool,
    id: i64,
) -> Result<Option<CategoryRow>, sqlx::Error> {
    sqlx::query_as::<_, CategoryRow>(
        "SELECT id, name, description, created_at, updated_at \
            FROM categories \
            WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn list(
    pool: &PgPool,
    pagination: &Pagination,
    search: Option<&str>,
) -> Result<(Vec<CategoryRow>, i64), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *transaction)
        .await?;

    let mut count_query = QueryBuilder::<Postgres>::new(
        "SELECT COUNT(*) FROM categories WHERE TRUE",
    );
    add_search(&mut count_query, search);
    let total = count_query
        .build_query_scalar::<i64>()
        .fetch_one(&mut *transaction)
        .await?;

    let mut rows_query = QueryBuilder::<Postgres>::new(
        "SELECT id, name, description, created_at, updated_at FROM categories WHERE TRUE",
    );
    add_search(&mut rows_query, search);
    let rows = rows_query
        .push(" ORDER BY id ASC LIMIT ")
        .push_bind(i64::from(pagination.per_page))
        .push(" OFFSET ")
        .push_bind(pagination.offset())
        .build_query_as::<CategoryRow>()
        .fetch_all(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok((rows, total))
}

fn add_search(query: &mut QueryBuilder<Postgres>, search: Option<&str>) {
    if let Some(search) = search {
        let pattern = escape_like_pattern(search);
        query
            .push(" AND (name LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR COALESCE(description, '') LIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '!')");
    }
}

pub async fn update(
    pool: &PgPool,
    id: i64,
    input: ValidatedCategory,
) -> Result<Option<CategoryRow>, sqlx::Error> {
    sqlx::query_as::<_, CategoryRow>(
        "UPDATE categories \
        SET name = $1, \
            description = $2, \
            updated_at = to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
        WHERE id = $3 \
        RETURNING id, name, description, created_at, updated_at",
    )
    .bind(input.name)
    .bind(input.description)
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn delete(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM categories WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() == 1)
}
