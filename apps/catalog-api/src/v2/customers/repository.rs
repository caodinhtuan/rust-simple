use super::model::{
    AddressRow, CustomerRow, ValidAddressInput, ValidCustomerInput,
};
use crate::shared::pagination::{Pagination, escape_like_pattern};
use sqlx::{PgPool, Postgres, QueryBuilder};

pub async fn create_customer(
    pool: &PgPool,
    input: ValidCustomerInput,
) -> Result<CustomerRow, sqlx::Error> {
    sqlx::query_as::<_, CustomerRow>(
        "INSERT INTO customers(email, full_name, status) \
            VALUES ($1, $2, $3) \
            RETURNING id, email, full_name, status, created_at, updated_at",
    )
    .bind(input.email)
    .bind(input.full_name)
    .bind(input.status)
    .fetch_one(pool)
    .await
}

pub async fn list_customers(
    pool: &PgPool,
    page: &Pagination,
    status: Option<&str>,
    search: Option<&str>,
) -> Result<(Vec<CustomerRow>, i64), sqlx::Error> {
    let search = search.filter(|value| !value.trim().is_empty());
    let mut count = QueryBuilder::<Postgres>::new(
        "SELECT COUNT(*) FROM customers WHERE TRUE",
    );
    if let Some(status) = status {
        count.push(" AND status = ").push_bind(status);
    }
    if let Some(search) = search {
        let pattern = escape_like_pattern(search.trim());
        count
            .push(" AND (full_name ILIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR email ILIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '!')");
    }
    let total = count.build_query_scalar::<i64>().fetch_one(pool).await?;

    let mut rows = QueryBuilder::<Postgres>::new(
        "SELECT id, email, full_name, status, created_at, updated_at \
        FROM customers \
        WHERE TRUE",
    );
    if let Some(status) = status {
        rows.push(" AND status = ").push_bind(status);
    }
    if let Some(search) = search {
        let pattern = escape_like_pattern(search.trim());
        rows.push(" AND (full_name ILIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR email ILIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '!')");
    }
    let rows = rows
        .push(" ORDER BY id ASC LIMIT ")
        .push_bind(i64::from(page.per_page))
        .push(" OFFSET ")
        .push_bind(page.offset())
        .build_query_as::<CustomerRow>()
        .fetch_all(pool)
        .await?;
    Ok((rows, total))
}

pub async fn find_customer(
    pool: &PgPool,
    id: i64,
) -> Result<Option<CustomerRow>, sqlx::Error> {
    sqlx::query_as::<_, CustomerRow>(
        "SELECT id, email, full_name, status, created_at, updated_at FROM customers WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn update_customer(
    pool: &PgPool,
    id: i64,
    input: ValidCustomerInput,
) -> Result<Option<CustomerRow>, sqlx::Error> {
    sqlx::query_as::<_, CustomerRow>(
        "UPDATE customers \
                SET email = $1, \
                full_name = $2, \
                status = $3, \
                updated_at = to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
        WHERE id = $4 \
        RETURNING id, email, full_name, status, created_at, updated_at"
    )
    .bind(input.email)
    .bind(input.full_name)
    .bind(input.status)
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn delete_customer(
    pool: &PgPool,
    id: i64,
) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query("DELETE FROM customers WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected()
        == 1)
}

pub async fn customer_exists(
    pool: &PgPool,
    id: i64,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM customers WHERE id = $1)")
        .bind(id)
        .fetch_one(pool)
        .await
}

pub async fn create_address(
    pool: &PgPool,
    customer_id: i64,
    input: ValidAddressInput,
) -> Result<AddressRow, sqlx::Error> {
    sqlx::query_as::<_, AddressRow>(
        "INSERT INTO customer_addresses(customer_id, recipient_name, phone, address_line, city) \
            VALUES ($1, $2, $3, $4, $5) \
            RETURNING id, customer_id, recipient_name, phone, address_line, city, created_at, updated_at"
    )
    .bind(customer_id)
    .bind(input.recipient_name)
    .bind(input.phone)
    .bind(input.address_line)
    .bind(input.city)
    .fetch_one(pool)
    .await
}

pub async fn list_addresses(
    pool: &PgPool,
    customer_id: i64,
    page: &Pagination,
) -> Result<(Vec<AddressRow>, i64), sqlx::Error> {
    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM customer_addresses WHERE customer_id = $1",
    )
    .bind(customer_id)
    .fetch_one(pool)
    .await?;
    let rows = sqlx::query_as::<_, AddressRow>(
        "SELECT id, customer_id, recipient_name, phone, address_line, city, created_at, updated_at \
            FROM customer_addresses WHERE customer_id = $1 \
            ORDER BY id ASC \
            LIMIT $2 \
            OFFSET $3")
        .bind(customer_id)
        .bind(i64::from(page.per_page))
        .bind(page.offset())
        .fetch_all(pool)
        .await?;
    Ok((rows, total))
}

pub async fn find_address(
    pool: &PgPool,
    customer_id: i64,
    address_id: i64,
) -> Result<Option<AddressRow>, sqlx::Error> {
    sqlx::query_as::<_, AddressRow>(
        "SELECT id, customer_id, recipient_name, phone, address_line, city, created_at, updated_at \
            FROM customer_addresses \
            WHERE customer_id = $1 AND id = $2"
        )
        .bind(customer_id)
        .bind(address_id)
        .fetch_optional(pool)
        .await
}

pub async fn update_address(
    pool: &PgPool,
    customer_id: i64,
    address_id: i64,
    input: ValidAddressInput,
) -> Result<Option<AddressRow>, sqlx::Error> {
    sqlx::query_as::<_, AddressRow>(
        "UPDATE customer_addresses \
            SET recipient_name = $1, \
                phone = $2, \
                address_line = $3, \
                city = $4, \
                updated_at = to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
            WHERE customer_id = $5 AND id = $6 \
            RETURNING id, customer_id, recipient_name, phone, address_line, city, created_at, updated_at")
        .bind(input.recipient_name)
        .bind(input.phone)
        .bind(input.address_line)
        .bind(input.city)
        .bind(customer_id)
        .bind(address_id)
        .fetch_optional(pool)
        .await
}

pub async fn delete_address(
    pool: &PgPool,
    customer_id: i64,
    address_id: i64,
) -> Result<bool, sqlx::Error> {
    Ok(sqlx::query(
        "DELETE FROM customer_addresses \
                WHERE customer_id = $1 AND id = $2",
    )
    .bind(customer_id)
    .bind(address_id)
    .execute(pool)
    .await?
    .rows_affected()
        == 1)
}
