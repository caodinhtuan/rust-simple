//! SQL Category, không phụ thuộc HTTP status hoặc Axum response.

//! SQL Category, không phụ thuộc HTTP status hoặc Axum response.
//! QueryBuilder chỉ bind dữ liệu người dùng; cấu trúc SQL được giữ cố định.

use super::model::{CategoryRow, ValidatedCategory};
use crate::pagination::{Pagination, escape_like_pattern};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

pub async fn create(
    pool: &SqlitePool,
    input: ValidatedCategory,
) -> Result<CategoryRow, sqlx::Error> {
    sqlx::query_as::<_, CategoryRow>(
        "INSERT INTO categories(name, description) \
            VALUES (?, ?) \
            RETURNING id, name, description, created_at, updated_at",
    )
    .bind(input.name)
    .bind(input.description)
    .fetch_one(pool)
    .await
}
pub async fn find_by_id(
    pool: &SqlitePool,
    identifier: i64,
) -> Result<Option<CategoryRow>, sqlx::Error> {
    sqlx::query_as::<_, CategoryRow>(
        "SELECT id, name, description, created_at, updated_at FROM categories WHERE id = ?",
    )
    .bind(identifier)
    .fetch_optional(pool)
    .await
}

pub async fn list(
    pool: &SqlitePool,
    pagination: &Pagination,
    search: Option<&str>,
) -> Result<(Vec<CategoryRow>, i64), sqlx::Error> {
    let mut transaction = pool.begin().await?;
    let mut count_query = QueryBuilder::<Sqlite>::new(
        "SELECT COUNT(*) FROM categories WHERE 1 = 1",
    );
    add_category_search(&mut count_query, search);
    let total = count_query
        .build_query_scalar::<i64>()
        .fetch_one(&mut *transaction)
        .await?;

    let mut rows_query = QueryBuilder::<Sqlite>::new(
        "SELECT id, name, description, created_at, updated_at FROM categories WHERE 1 = 1",
    );
    add_category_search(&mut rows_query, search);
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

fn add_category_search(query: &mut QueryBuilder<Sqlite>, search: Option<&str>) {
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
    pool: &SqlitePool,
    identifier: i64,
    input: ValidatedCategory,
) -> Result<Option<CategoryRow>, sqlx::Error> {
    sqlx::query_as::<_, CategoryRow>(
        "UPDATE categories \
         SET name = ?, description = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
         WHERE id = ? RETURNING id, name, description, created_at, updated_at",
    )
    .bind(input.name)
    .bind(input.description)
    .bind(identifier)
    .fetch_optional(pool)
    .await
}

pub async fn delete(
    pool: &SqlitePool,
    identifier: i64,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM categories WHERE id = ?")
        .bind(identifier)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() == 1)
}
