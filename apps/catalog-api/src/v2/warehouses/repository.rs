//! PostgreSQL queries for warehouse records.

use super::model::WarehouseRow;
use crate::{
    pagination::Pagination,
    shared::{
        domain::warehouses::WarehouseInput, pagination::escape_like_pattern,
    },
};
use sqlx::{PgPool, Postgres, QueryBuilder};

pub async fn create(
    pool: &PgPool,
    input: WarehouseInput,
) -> Result<WarehouseRow, sqlx::Error> {
    sqlx::query_as::<_, WarehouseRow>(
        "INSERT INTO warehouses(code,name,status) \
            VALUES ($1,$2,$3) \
            RETURNING id,code,name,status,created_at,updated_at",
    )
    .bind(input.code)
    .bind(input.name)
    .bind(input.status)
    .fetch_one(pool)
    .await
}

pub async fn find_by_id(
    pool: &PgPool,
    id: i64,
) -> Result<Option<WarehouseRow>, sqlx::Error> {
    sqlx::query_as::<_, WarehouseRow>(
        "SELECT id,code,name,status,created_at,updated_at \
            FROM warehouses \
            WHERE id=$1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn list(
    pool: &PgPool,
    page: &Pagination,
    status: Option<&str>,
    search: Option<&str>,
) -> Result<(Vec<WarehouseRow>, i64), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .execute(&mut *tx)
        .await?;
    let mut count = QueryBuilder::<Postgres>::new(
        "SELECT COUNT(*) FROM warehouses WHERE TRUE",
    );
    if let Some(status) = status {
        count.push(" AND status = ").push_bind(status);
    }
    let search = search.filter(|value| !value.trim().is_empty());
    if let Some(search) = search {
        let pattern = escape_like_pattern(search.trim());
        count
            .push(" AND (name ILIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR code ILIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '!')");
    }
    let total = count
        .build_query_scalar::<i64>()
        .fetch_one(&mut *tx)
        .await?;
    let mut rows = QueryBuilder::<Postgres>::new(
        "SELECT id,code,name,status,created_at,updated_at FROM warehouses WHERE TRUE",
    );
    if let Some(status) = status {
        rows.push(" AND status = ").push_bind(status);
    }
    if let Some(search) = search {
        let pattern = escape_like_pattern(search.trim());
        rows.push(" AND (name ILIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR code ILIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '!')");
    }
    let data = rows
        .push(" ORDER BY id ASC LIMIT ")
        .push_bind(i64::from(page.per_page))
        .push(" OFFSET ")
        .push_bind(page.offset())
        .build_query_as::<WarehouseRow>()
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((data, total))
}

pub async fn update(
    pool: &PgPool,
    id: i64,
    input: WarehouseInput,
) -> Result<Option<WarehouseRow>, sqlx::Error> {
    sqlx::query_as::<_, WarehouseRow>(
        "UPDATE warehouses \
                SET code=$1, \
                name=$2, \
                status=$3, \
                updated_at=to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
            WHERE id=$4 \
            RETURNING id,code,name,status,created_at,updated_at"
        )
        .bind(input.code)
        .bind(input.name)
        .bind(input.status)
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn delete(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM warehouses WHERE id=$1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() == 1)
}
