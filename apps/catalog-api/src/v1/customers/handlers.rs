//! Customer CRUD và nested Address handlers; mọi Address query luôn lọc owner ID.

use super::model::{
    Address, AddressInput, AddressPage, Customer, CustomerInput, CustomerPage,
    CustomerQuery,
};

use crate::{
    AppError, AppState,
    common::{ExistingResource, positive_id, require_resource},
    db_error::{self, DbOperation},
    internal_error,
    pagination::{Pagination, escape_like_pattern},
};
use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::StatusCode,
};
use sqlx::{QueryBuilder, Sqlite};

#[utoipa::path(
    post,
    path="/api/v1/customers",
    request_body=CustomerInput,
    responses(
        (status=201, body=Customer),
        (status=409, body=crate::error::ApiErrorResponse),
        (status=422, body=crate::error::ApiErrorResponse)
    ),
    operation_id="createCustomer",
    tag="customers"
)]
pub async fn create(
    State(state): State<AppState>,
    body: Result<Json<CustomerInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Customer>), AppError> {
    let Json(input) = body.map_err(AppError::from)?;
    let input = input.validate()?;
    let row = sqlx::query_as::<_, Customer>(
        "INSERT INTO customers(email, full_name, status) \
        VALUES (?, ?, ?) \
        RETURNING id, email, full_name, status, created_at, updated_at",
    )
    .bind(input.email)
    .bind(input.full_name)
    .bind(input.status)
    .fetch_one(&state.pool)
    .await
    .map_err(|error| {
        db_error::map_sqlx_error(error, DbOperation::Write, "write customer")
    })?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[utoipa::path(
    get,
    path="/api/v1/customers",
    params(
        ("page"=Option<u32>, Query),
        ("per_page"=Option<u32>, Query),
        ("status"=Option<String>, Query),
        ("q"=Option<String>, Query)
    ),
    responses(
        (status=200, body=CustomerPage)
    ),
    operation_id="listCustomers",
    tag="customers"
)]
pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<CustomerQuery>, QueryRejection>,
) -> Result<Json<CustomerPage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    let page = Pagination::from_values(query.page, query.per_page)?;
    if query
        .status
        .as_deref()
        .is_some_and(|status| !matches!(status, "active" | "inactive"))
    {
        return Err(AppError::InvalidQuery);
    }
    let search = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let mut count = QueryBuilder::<Sqlite>::new(
        "SELECT COUNT(*) FROM customers WHERE TRUE",
    );
    if let Some(status) = query.status.as_deref() {
        count.push(" AND status = ").push_bind(status);
    }
    if let Some(search) = search {
        let pattern = escape_like_pattern(search);
        count
            .push(" AND (full_name LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR email LIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '!')");
    }
    let total = count
        .build_query_scalar::<i64>()
        .fetch_one(&state.pool)
        .await
        .map_err(|e| internal_error("count customers", e))?;

    let mut rows = QueryBuilder::<Sqlite>::new(
        "SELECT id, email, full_name, status, created_at, updated_at FROM customers WHERE TRUE",
    );
    if let Some(status) = query.status.as_deref() {
        rows.push(" AND status = ").push_bind(status);
    }
    if let Some(search) = search {
        let pattern = escape_like_pattern(search);
        rows.push(" AND (full_name LIKE ")
            .push_bind(pattern.clone())
            .push(" ESCAPE '!' OR email LIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '!')");
    }
    let data = rows
        .push(" ORDER BY id ASC LIMIT ")
        .push_bind(i64::from(page.per_page))
        .push(" OFFSET ")
        .push_bind(page.offset())
        .build_query_as::<Customer>()
        .fetch_all(&state.pool)
        .await
        .map_err(|e| internal_error("list customers", e))?;
    Ok(Json(CustomerPage {
        data,
        pagination: page.metadata(total),
    }))
}

#[utoipa::path(
    get,
    path="/api/v1/customers/{id}",
    params(("id"=i64, Path)),
    responses(
        (status=200, body=Customer),
        (status=404, body=crate::error::ApiErrorResponse)
    ),
    operation_id="getCustomer",
    tag="customers"
)]
pub async fn detail(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<Customer>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let row = sqlx::query_as::<_, Customer>(
        "SELECT id, email, full_name, status, created_at, updated_at FROM customers WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| internal_error("load customer", e))?
    .ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    put,
    path="/api/v1/customers/{id}",
params(("id"=i64, Path)),
    request_body=CustomerInput,
    responses(
        (status=200, body=Customer),
        (status=404, body=crate::error::ApiErrorResponse),
        (status=409, body=crate::error::ApiErrorResponse),
        (status=422, body=crate::error::ApiErrorResponse)
    ),
    operation_id="updateCustomer",
    tag="customers"
)]
pub async fn update(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<CustomerInput>, JsonRejection>,
) -> Result<Json<Customer>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(input) = body.map_err(AppError::from)?;
    let input = input.validate()?;
    let row = sqlx::query_as::<_, Customer>(
        "UPDATE customers \
        SET email = ?, full_name = ?, status = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
        WHERE id = ? \
        RETURNING id, email, full_name, status, created_at, updated_at")
        .bind(input.email)
        .bind(input.full_name)
        .bind(input.status)
        .bind(id)
        .fetch_optional(&state.pool)
        .await
        .map_err(|error| db_error::map_sqlx_error(error, DbOperation::Write, "write customer"))
        ?.ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path="/api/v1/customers/{id}",
    params(("id"=i64, Path)),
    responses(
        (status=204),
        (status=404, body=crate::error::ApiErrorResponse),
        (status=409, body=crate::error::ApiErrorResponse)
    ),
    operation_id="deleteCustomer",
    tag="customers"
)]
pub async fn delete(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let result = sqlx::query("DELETE FROM customers WHERE id = ?")
        .bind(id)
        .execute(&state.pool)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Delete,
                "delete customer",
            )
        })?;
    if result.rows_affected() == 1 {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

#[utoipa::path(
    post,
    path="/api/v1/customers/{id}/addresses",
    params(("id"=i64, Path)),
    request_body=AddressInput,
    responses(
        (status=201, body=Address),
        (status=404, body=crate::error::ApiErrorResponse),
        (status=422, body=crate::error::ApiErrorResponse)
    ),
    operation_id="createCustomerAddress",
    tag="addresses"
)]
pub async fn address_create(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<AddressInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Address>), AppError> {
    let Path(customer_id) = path.map_err(AppError::from)?;
    positive_id(customer_id)?;
    require_resource(
        &state.pool,
        ExistingResource::Customer,
        customer_id,
        "check customer",
    )
    .await?;
    let Json(input) = body.map_err(AppError::from)?;
    let input = input.validate()?;
    let row = sqlx::query_as::<_, Address>(
        "INSERT INTO customer_addresses(customer_id, recipient_name, phone, address_line, city) \
            VALUES (?, ?, ?, ?, ?) \
            RETURNING id, customer_id, recipient_name, phone, address_line, city, created_at, updated_at")
        .bind(customer_id)
        .bind(input.recipient_name)
        .bind(input.phone)
        .bind(input.address_line)
        .bind(input.city)
        .fetch_one(&state.pool)
        .await
        .map_err(|e| internal_error("create address", e))?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[utoipa::path(
    get,
    path="/api/v1/customers/{id}/addresses",
    params(
        ("id"=i64, Path),
        ("page"=Option<u32>, Query),
        ("per_page"=Option<u32>, Query)
    ),
    responses(
        (status=200, body=AddressPage),
        (status=404, body=crate::error::ApiErrorResponse)
    ),
    operation_id="listCustomerAddresses",
    tag="addresses"
)]
pub async fn address_list(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    query: Result<Query<CustomerQuery>, QueryRejection>,
) -> Result<Json<AddressPage>, AppError> {
    let Path(customer_id) = path.map_err(AppError::from)?;
    positive_id(customer_id)?;
    require_resource(
        &state.pool,
        ExistingResource::Customer,
        customer_id,
        "check customer",
    )
    .await?;
    let Query(query) = query.map_err(AppError::from)?;
    let pagination = Pagination::from_values(query.page, query.per_page)?;
    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM customer_addresses WHERE customer_id = ?",
    )
    .bind(customer_id)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| internal_error("count addresses", e))?;
    let data = sqlx::query_as::<_, Address>(
        "SELECT id, customer_id, recipient_name, phone, address_line, city, created_at, updated_at \
            FROM customer_addresses \
            WHERE customer_id = ? \
            ORDER BY id ASC \
            LIMIT ? OFFSET ?")
        .bind(customer_id)
        .bind(i64::from(pagination.per_page))
        .bind(pagination.offset())
        .fetch_all(&state.pool)
        .await
        .map_err(|e| internal_error("list addresses", e))?;
    Ok(Json(AddressPage {
        data,
        pagination: pagination.metadata(total),
    }))
}

#[utoipa::path(
    get,
    path="/api/v1/customers/{customer_id}/addresses/{id}",
    params(
        ("customer_id"=i64, Path),
        ("id"=i64, Path)
    ),
    responses(
        (status=200, body=Address),
        (status=404, body=crate::error::ApiErrorResponse)
    ),
    operation_id="getCustomerAddress",
    tag="addresses"
)]
pub async fn address_detail(
    State(state): State<AppState>,
    path: Result<Path<(i64, i64)>, PathRejection>,
) -> Result<Json<Address>, AppError> {
    let Path((customer_id, address_id)) = path.map_err(AppError::from)?;
    positive_id(customer_id)?;
    positive_id(address_id)?;
    let row = address_find(&state.pool, customer_id, address_id).await?;
    Ok(Json(row))
}

async fn address_find(
    pool: &sqlx::SqlitePool,
    customer_id: i64,
    address_id: i64,
) -> Result<Address, AppError> {
    sqlx::query_as::<_, Address>(
        "SELECT id, customer_id, recipient_name, phone, address_line, city, created_at, updated_at \
            FROM customer_addresses \
            WHERE customer_id = ? AND id = ?")
        .bind(customer_id)
        .bind(address_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| internal_error("load owned address", e))
        ?.ok_or(AppError::NotFound)
}

#[utoipa::path(
    put,
    path="/api/v1/customers/{customer_id}/addresses/{id}",
    params(
        ("customer_id"=i64, Path),
        ("id"=i64, Path)
    ),
    request_body=AddressInput,
    responses(
        (status=200, body=Address),
        (status=404, body=crate::error::ApiErrorResponse),
        (status=422, body=crate::error::ApiErrorResponse)
    ),
    operation_id="updateCustomerAddress",
    tag="addresses"
)]
pub async fn address_update(
    State(state): State<AppState>,
    path: Result<Path<(i64, i64)>, PathRejection>,
    body: Result<Json<AddressInput>, JsonRejection>,
) -> Result<Json<Address>, AppError> {
    let Path((customer_id, address_id)) = path.map_err(AppError::from)?;
    positive_id(customer_id)?;
    positive_id(address_id)?;
    let Json(input) = body.map_err(AppError::from)?;
    let input = input.validate()?;
    let row = sqlx::query_as::<_, Address>(
        "UPDATE customer_addresses \
        SET recipient_name = ?, phone = ?, address_line = ?, city = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
        WHERE customer_id = ? AND id = ? \
        RETURNING id, customer_id, recipient_name, phone, address_line, city, created_at, updated_at")
        .bind(input.recipient_name)
        .bind(input.phone)
        .bind(input.address_line)
        .bind(input.city)
        .bind(customer_id)
        .bind(address_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(|e|internal_error("update owned address", e))
        ?.ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path="/api/v1/customers/{customer_id}/addresses/{id}",
    params(
        ("customer_id"=i64, Path),
        ("id"=i64, Path)
    ),
    responses(
        (status=204),
        (status=404, body=crate::error::ApiErrorResponse)
    ),
    operation_id="deleteCustomerAddress",
    tag="addresses"
)]
pub async fn address_delete(
    State(state): State<AppState>,
    path: Result<Path<(i64, i64)>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let Path((customer_id, address_id)) = path.map_err(AppError::from)?;
    positive_id(customer_id)?;
    positive_id(address_id)?;
    let result = sqlx::query(
        "DELETE FROM customer_addresses WHERE customer_id = ? AND id = ?",
    )
    .bind(customer_id)
    .bind(address_id)
    .execute(&state.pool)
    .await
    .map_err(|e| internal_error("delete owned address", e))?;
    if result.rows_affected() == 1 {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}
