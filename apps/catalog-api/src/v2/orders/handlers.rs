use super::{model::*, repository};
use crate::{
    AppError,
    shared::{pagination::Pagination, validation::positive_id},
    v2::app::AppState,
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
    path = "/api/v2/orders",
    request_body = CreateOrderInput,
    responses(
        (status = 201, body = OrderDetail),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "orders"
)]
pub async fn create(
    State(state): State<AppState>,
    body: Result<Json<CreateOrderInput>, JsonRejection>,
) -> Result<(StatusCode, Json<OrderDetail>), AppError> {
    let Json(input) = body.map_err(AppError::from)?;
    let order = repository::create(&state.pool, input).await?;
    Ok((StatusCode::CREATED, Json(order)))
}

#[utoipa::path(
    get,
    path = "/api/v2/orders/{id}",
    params(("id" = i64, Path)),
    responses(
        (status = 200, body = OrderDetail),
        (status = 404, body = crate::error::ApiErrorResponse)
    ),
    tag = "orders"
)]
pub async fn get(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<OrderDetail>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    Ok(Json(repository::detail(&state.pool, id).await?))
}

#[utoipa::path(
    get,
    path = "/api/v2/orders",
    params(OrderQuery),
    responses((status = 200, body = OrderPage)),
    tag = "orders"
)]
pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<OrderQuery>, QueryRejection>,
) -> Result<Json<OrderPage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    let page = Pagination::from_values(query.page, query.per_page)?;
    let (data, total) = repository::list(&state.pool, query, &page).await?;
    Ok(Json(OrderPage { data, pagination: page.metadata(total) }))
}

#[utoipa::path(
    post,
    path = "/api/v2/orders/{id}/confirm",
    params(
        ("id" = i64, Path)
    ),
    request_body = EmptyCommand,
    responses(
        (status = 200, body = OrderDetail),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 503, body = crate::error::ApiErrorResponse)
    ),
    tag = "orders"
)]
pub async fn confirm(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<EmptyCommand>, JsonRejection>,
) -> Result<Json<OrderDetail>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(_) = body.map_err(AppError::from)?;
    Ok(Json(repository::transition(&state.pool, id, true).await?))
}

#[utoipa::path(
    post,
    path = "/api/v2/orders/{id}/cancel",
    params(
        ("id" = i64, Path)
    ),
    request_body = EmptyCommand,
    responses(
        (status = 200, body = OrderDetail),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 503, body = crate::error::ApiErrorResponse)
    ),
    tag = "orders"
)]
pub async fn cancel(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<EmptyCommand>, JsonRejection>,
) -> Result<Json<OrderDetail>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(_) = body.map_err(AppError::from)?;
    Ok(Json(repository::transition(&state.pool, id, false).await?))
}
