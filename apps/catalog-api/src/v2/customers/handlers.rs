use super::{model::*, repository};
use crate::{
    AppError, internal_error,
    shared::{pagination::Pagination, validation::positive_id},
    v2::{
        app::AppState,
        db_error::{self, DbOperation},
    },
};
use axum::{
    Json,
    extract::{
        Path, Query, State,
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::StatusCode,
};

#[utoipa::path(
    post,
    path = "/api/v2/customers",
    request_body = CustomerInputDto,
    responses(
        (status = 201, body = CustomerRow),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "customers"
)]
pub async fn create(
    State(state): State<AppState>,
    body: Result<Json<CustomerInputDto>, JsonRejection>,
) -> Result<(StatusCode, Json<CustomerRow>), AppError> {
    let Json(input) = body.map_err(AppError::from)?;
    let row = repository::create_customer(&state.pool, input.validate()?)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "create customer",
            )
        })?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[utoipa::path(
    get,
    path = "/api/v2/customers",
    params(CustomerQuery),
    responses((status = 200, body = CustomerPage)),
    tag = "customers"
)]
pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<CustomerQuery>, QueryRejection>,
) -> Result<Json<CustomerPage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    if query
        .status
        .as_deref()
        .is_some_and(|status| !matches!(status, "active" | "inactive"))
    {
        return Err(AppError::InvalidQuery);
    }
    let page = Pagination::from_values(query.page, query.per_page)?;
    let (data, total) = repository::list_customers(
        &state.pool,
        &page,
        query.status.as_deref(),
        query.q.as_deref(),
    )
    .await
    .map_err(|error| internal_error("list customers", error))?;
    Ok(Json(CustomerPage {
        data,
        pagination: page.metadata(total),
    }))
}

#[utoipa::path(
    get,
    path = "/api/v2/customers/{id}",
    params(("id" = i64, Path)),
    responses(
        (status = 200, body = CustomerRow),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    tag = "customers"
)]
pub async fn detail(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<CustomerRow>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let row = repository::find_customer(&state.pool, id)
        .await
        .map_err(|error| internal_error("load customer", error))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    put,
    path = "/api/v2/customers/{id}",
    params(
        ("id" = i64, Path)
    ),
    request_body = CustomerInputDto,
    responses(
        (status = 200, body = CustomerRow),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "customers"
)]
pub async fn update(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<CustomerInputDto>, JsonRejection>,
) -> Result<Json<CustomerRow>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(input) = body.map_err(AppError::from)?;
    let row = repository::update_customer(&state.pool, id, input.validate()?)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "update customer",
            )
        })?
        .ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path = "/api/v2/customers/{id}",
    params(("id" = i64, Path)),
    responses(
        (status = 204),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse)
    ),
    tag = "customers"
)]
pub async fn delete(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    if repository::delete_customer(&state.pool, id)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Delete,
                "delete customer",
            )
        })?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}

#[utoipa::path(
    post,
    path = "/api/v2/customers/{id}/addresses",
    params(
        ("id" = i64, Path)
    ),
    request_body = AddressInputDto,
    responses(
        (status = 201, body = AddressRow),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "addresses"
)]
pub async fn address_create(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<AddressInputDto>, JsonRejection>,
) -> Result<(StatusCode, Json<AddressRow>), AppError> {
    let Path(customer_id) = path.map_err(AppError::from)?;
    positive_id(customer_id)?;
    if !repository::customer_exists(&state.pool, customer_id)
        .await
        .map_err(|error| internal_error("check customer for address", error))?
    {
        return Err(AppError::NotFound);
    }
    let Json(input) = body.map_err(AppError::from)?;
    let row =
        repository::create_address(&state.pool, customer_id, input.validate()?)
            .await
            .map_err(|error| {
                internal_error("create customer address", error)
            })?;
    Ok((StatusCode::CREATED, Json(row)))
}

#[utoipa::path(
    get,
    path = "/api/v2/customers/{id}/addresses",
    params(("id" = i64, Path), CustomerQuery),
    responses(
        (status = 200, body = AddressPage),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    tag = "addresses"
)]
pub async fn address_list(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    query: Result<Query<CustomerQuery>, QueryRejection>,
) -> Result<Json<AddressPage>, AppError> {
    let Path(customer_id) = path.map_err(AppError::from)?;
    positive_id(customer_id)?;
    if !repository::customer_exists(&state.pool, customer_id)
        .await
        .map_err(|error| {
            internal_error("check customer for addresses", error)
        })?
    {
        return Err(AppError::NotFound);
    }
    let Query(query) = query.map_err(AppError::from)?;
    let page = Pagination::from_values(query.page, query.per_page)?;
    let (data, total) =
        repository::list_addresses(&state.pool, customer_id, &page)
            .await
            .map_err(|error| {
                internal_error("list customer addresses", error)
            })?;
    Ok(Json(AddressPage { data, pagination: page.metadata(total) }))
}

#[utoipa::path(
    get,
    path = "/api/v2/customers/{customer_id}/addresses/{address_id}",
    params(
        ("customer_id" = i64, Path),
        ("address_id" = i64, Path)
    ),
    responses(
        (status = 200, body = AddressRow),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    tag = "addresses"
)]
pub async fn address_detail(
    State(state): State<AppState>,
    path: Result<Path<(i64, i64)>, PathRejection>,
) -> Result<Json<AddressRow>, AppError> {
    let Path((customer_id, address_id)) = path.map_err(AppError::from)?;
    positive_id(customer_id)?;
    positive_id(address_id)?;
    let row = repository::find_address(&state.pool, customer_id, address_id)
        .await
        .map_err(|error| internal_error("load owned address", error))?
        .ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    put,
    path = "/api/v2/customers/{customer_id}/addresses/{address_id}",
    params(
        ("customer_id" = i64, Path),
        ("address_id" = i64, Path)
    ),
    request_body = AddressInputDto,
    responses(
        (status = 200, body = AddressRow),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "addresses"
)]
pub async fn address_update(
    State(state): State<AppState>,
    path: Result<Path<(i64, i64)>, PathRejection>,
    body: Result<Json<AddressInputDto>, JsonRejection>,
) -> Result<Json<AddressRow>, AppError> {
    let Path((customer_id, address_id)) = path.map_err(AppError::from)?;
    positive_id(customer_id)?;
    positive_id(address_id)?;
    let Json(input) = body.map_err(AppError::from)?;
    let row = repository::update_address(
        &state.pool,
        customer_id,
        address_id,
        input.validate()?,
    )
    .await
    .map_err(|error| internal_error("update owned address", error))?
    .ok_or(AppError::NotFound)?;
    Ok(Json(row))
}

#[utoipa::path(
    delete,
    path = "/api/v2/customers/{customer_id}/addresses/{address_id}",
    params(
        ("customer_id" = i64, Path),
        ("address_id" = i64, Path)
    ),
    responses(
        (status = 204),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    tag = "addresses"
)]
pub async fn address_delete(
    State(state): State<AppState>,
    path: Result<Path<(i64, i64)>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let Path((customer_id, address_id)) = path.map_err(AppError::from)?;
    positive_id(customer_id)?;
    positive_id(address_id)?;
    if repository::delete_address(&state.pool, customer_id, address_id)
        .await
        .map_err(|error| internal_error("delete owned address", error))?
    {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::NotFound)
    }
}
