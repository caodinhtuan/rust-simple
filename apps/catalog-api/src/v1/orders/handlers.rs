//! Order draft service: read sources, take immutable snapshots, and insert all rows in one transaction.

use super::model::{
    CreateOrderInput, EmptyCommand, OrderDetail, OrderItem, OrderPage,
    OrderQuery, OrderRow,
};
use crate::shared::order_creation::{ProductSnapshot, snapshot_lines};
use crate::{
    AppError, AppState, common::positive_id, internal_error,
    pagination::Pagination,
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
use std::collections::HashSet;

#[utoipa::path(
    post,
    path="/api/v1/orders",
    request_body=CreateOrderInput,
    responses(
        (status=201, body=OrderDetail),
        (status=422, body=crate::error::ApiErrorResponse),
        (status=409, body=crate::error::ApiErrorResponse)
    ),
    operation_id="createOrder",
    tag="orders"
)]
pub async fn create(
    State(state): State<AppState>,
    body: Result<Json<CreateOrderInput>, JsonRejection>,
) -> Result<(StatusCode, Json<OrderDetail>), AppError> {
    let Json(input) = body.map_err(AppError::from)?;
    if input.customer_id <= 0
        || input.warehouse_id <= 0
        || input.address_id <= 0
    {
        return Err(AppError::validation_field(
            "ids",
            "customer, warehouse, and address IDs must be positive",
        ));
    }
    if input.items.is_empty() || input.items.len() > 100 {
        return Err(AppError::validation_field(
            "items",
            "must contain 1 to 100 items",
        ));
    }
    let mut ids = HashSet::new();
    for item in &input.items {
        if item.product_id <= 0 || !(1..=10000).contains(&item.quantity) {
            return Err(AppError::validation_field(
                "items",
                "product IDs must be positive and quantity must be 1 to 10000",
            ));
        }
        if !ids.insert(item.product_id) {
            return Err(AppError::validation_field(
                "items",
                "duplicate product IDs are not allowed",
            ));
        }
    }
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|e| internal_error("begin order creation", e))?;
    let customer: Option<(String,)> =
        sqlx::query_as("SELECT status FROM customers WHERE id = ?")
            .bind(input.customer_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| internal_error("load order customer", e))?;
    match customer {
        None => {
            return Err(AppError::validation_field(
                "customer_id",
                "must reference an existing customer",
            ));
        }
        Some((status,)) if status != "active" => {
            return Err(AppError::validation_field(
                "customer_id",
                "customer must be active",
            ));
        }
        _ => {}
    }
    let warehouse: Option<(String,)> =
        sqlx::query_as("SELECT status FROM warehouses WHERE id = ?")
            .bind(input.warehouse_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| internal_error("load order warehouse", e))?;
    match warehouse {
        None => {
            return Err(AppError::validation_field(
                "warehouse_id",
                "must reference an existing warehouse",
            ));
        }
        Some((status,)) if status != "active" => {
            return Err(AppError::validation_field(
                "warehouse_id",
                "warehouse must be active",
            ));
        }
        _ => {}
    }
    let address: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT recipient_name, phone, address_line, city \
        FROM customer_addresses \
        WHERE customer_id = ? AND id = \
        ?",
    )
    .bind(input.customer_id)
    .bind(input.address_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| internal_error("load order address", e))?;
    let (recipient_name, phone, address_line, city) =
        address.ok_or_else(|| {
            AppError::validation_field(
                "address_id",
                "must belong to this customer",
            )
        })?;
    let mut product_query = QueryBuilder::<Sqlite>::new(
        "SELECT id, sku, name, price_vnd, status FROM products WHERE id IN (",
    );
    let mut first_product = true;
    for product_id in &ids {
        if !first_product {
            product_query.push(", ");
        }
        product_query.push_bind(product_id);
        first_product = false;
    }
    product_query.push(")");
    let products = product_query
        .build_query_as::<ProductSnapshot>()
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| internal_error("load order products", e))?;
    let (product_snapshots, total) = snapshot_lines(&input.items, products)?;

    let order = sqlx::query_as::<_, OrderRow>(
        "INSERT INTO orders(customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, customer_name_snapshot) \
        VALUES (?, ?, 'draft', ?, ?, ?, ?, ?, (SELECT full_name FROM customers WHERE id = ?)) \
        RETURNING id, customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, created_at, updated_at, customer_name_snapshot")
        .bind(input.customer_id)
        .bind(input.warehouse_id)
        .bind(total)
        .bind(recipient_name)
        .bind(phone)
        .bind(address_line)
        .bind(city)
        .bind(input.customer_id)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error("insert order", e))?;
    // At most 100 rows / 600 parameters, within both backends' bind limits.
    let mut items_query = QueryBuilder::<Sqlite>::new(
        "INSERT INTO order_items(order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity) ",
    );
    items_query.push_values(
        &product_snapshots,
        |mut row, (product_id, quantity, sku, name, price)| {
            row.push_bind(order.id)
                .push_bind(*product_id)
                .push_bind(sku)
                .push_bind(name)
                .push_bind(*price)
                .push_bind(*quantity);
        },
    );
    items_query
        .build()
        .execute(&mut *tx)
        .await
        .map_err(|error| internal_error("insert order items", error))?;
    let items = read_items(&mut tx, order.id).await?;
    tx.commit()
        .await
        .map_err(|e| internal_error("commit order creation", e))?;
    Ok((StatusCode::CREATED, Json(OrderDetail { order, items })))
}

async fn read_items(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    order_id: i64,
) -> Result<Vec<OrderItem>, AppError> {
    sqlx::query_as::<_, OrderItem>(
        "SELECT order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity, created_at \
            FROM order_items WHERE order_id = ? \
            ORDER BY product_id ASC")
        .bind(order_id)
            .fetch_all(&mut **tx)
            .await
            .map_err(|e| internal_error("load order items", e))
}

async fn detail(
    pool: &sqlx::SqlitePool,
    id: i64,
) -> Result<OrderDetail, AppError> {
    let order = sqlx::query_as::<_, OrderRow>(
        "SELECT id, customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, created_at, updated_at, customer_name_snapshot \
            FROM orders WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(|e| internal_error("load order", e))
        ?.ok_or(AppError::NotFound)?;
    let items = sqlx::query_as::<_, OrderItem>(
        "SELECT order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity, created_at \
            FROM order_items WHERE order_id = ? \
            ORDER BY product_id ASC")
        .bind(id)
        .fetch_all(pool)
        .await
        .map_err(|e| internal_error("load order items", e))?;
    Ok(OrderDetail { order, items })
}

#[utoipa::path(
    get,
    path="/api/v1/orders/{id}",
    params(("id"=i64, Path)),
    responses(
        (status=200, body=OrderDetail),
        (status=404, body=crate::error::ApiErrorResponse)
    ),
    operation_id="getOrder",
    tag="orders"
)]
pub async fn get(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<OrderDetail>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    Ok(Json(detail(&state.pool, id).await?))
}

#[utoipa::path(
    get,
    path="/api/v1/orders",
    params(
        ("page"=Option<u32>, Query),
        ("per_page"=Option<u32>, Query),
        ("customer_id"=Option<i64>, Query),
        ("status"=Option<String>, Query),
        ("q"=Option<String>, Query)
    ),
    responses(
        (status=200, body=OrderPage)
    ),
    operation_id="listOrders",
    tag="orders"
)]
pub async fn list(
    State(state): State<AppState>,
    query: Result<Query<OrderQuery>, QueryRejection>,
) -> Result<Json<OrderPage>, AppError> {
    let Query(query) = query.map_err(AppError::from)?;
    let p = Pagination::from_values(query.page, query.per_page)?;
    let (data, total) =
        crate::v1::read_models::orders(&state.pool, query, &p).await?;
    Ok(Json(OrderPage { data, pagination: p.metadata(total) }))
}

#[utoipa::path(
    post,
    path="/api/v1/orders/{id}/confirm",
    params(("id"=i64, Path)),
    request_body=EmptyCommand,
    responses(
        (status=200, body=OrderDetail),
        (status=404, body=crate::error::ApiErrorResponse),
        (status=409, body=crate::error::ApiErrorResponse),
        (status=503, body=crate::error::ApiErrorResponse)
    ),
    operation_id="confirmOrder",
    tag="orders"
)]
pub async fn confirm(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<EmptyCommand>, JsonRejection>,
) -> Result<Json<OrderDetail>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(_) = body.map_err(AppError::from)?;
    transition(&state.pool, id, true).await.map(Json)
}

#[utoipa::path(
    post,
    path="/api/v1/orders/{id}/cancel",
    params(("id"=i64, Path)),
    request_body=EmptyCommand,
    responses(
        (status=200, body=OrderDetail),
        (status=404, body=crate::error::ApiErrorResponse),
        (status=409, body=crate::error::ApiErrorResponse),
        (status=503, body=crate::error::ApiErrorResponse)
    ),
    operation_id="cancelOrder",
    tag="orders"
)]
pub async fn cancel(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<EmptyCommand>, JsonRejection>,
) -> Result<Json<OrderDetail>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(_) = body.map_err(AppError::from)?;
    transition(&state.pool, id, false).await.map(Json)
}

async fn transition(
    pool: &sqlx::SqlitePool,
    order_id: i64,
    confirm: bool,
) -> Result<OrderDetail, AppError> {
    for attempt in 0..4_u64 {
        match transition_once(pool, order_id, confirm).await {
            Err(AppError::DatabaseBusy) if attempt < 3 => {
                tokio::time::sleep(std::time::Duration::from_millis(
                    10 * (attempt + 1),
                ))
                .await;
            }
            result => return result,
        }
    }
    Err(AppError::DatabaseBusy)
}

async fn transition_once(
    pool: &sqlx::SqlitePool,
    order_id: i64,
    confirm: bool,
) -> Result<OrderDetail, AppError> {
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| transition_db_error(e, "begin order transition"))?;
    let order: Option<(String, i64)> =
        sqlx::query_as("SELECT status, warehouse_id FROM orders WHERE id = ?")
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| transition_db_error(e, "load order state"))?;
    let (status, warehouse_id) = order.ok_or(AppError::NotFound)?;
    if confirm && status == "confirmed" || !confirm && status == "cancelled" {
        tx.commit().await.map_err(|e| {
            transition_db_error(e, "finish idempotent order command")
        })?;
        return detail(pool, order_id).await;
    }
    if confirm && status == "cancelled"
        || !confirm && status != "draft" && status != "confirmed"
    {
        return Err(AppError::InvalidOrderState);
    }
    if confirm {
        let items = read_items(&mut tx, order_id).await?;
        for item in items {
            let changed: Option<i64> = sqlx::query_scalar(
                "UPDATE inventory_balances \
                    SET quantity = quantity - ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
                    WHERE warehouse_id = ? AND product_id = ? AND quantity >= ? \
                    RETURNING quantity")
                .bind(item.quantity)
                .bind(warehouse_id)
                .bind(item.product_id)
                .bind(item.quantity)
                .fetch_optional(&mut *tx)
                .await
                .map_err(|e| transition_db_error(e, "decrement inventory"))?;
            if changed.is_none() {
                let available: i64 = sqlx::query_scalar(
                    "SELECT COALESCE((SELECT quantity \
                        FROM inventory_balances \
                        WHERE warehouse_id = ? AND product_id = ?), 0)",
                )
                .bind(warehouse_id)
                .bind(item.product_id)
                .fetch_one(&mut *tx)
                .await
                .map_err(|e| {
                    transition_db_error(e, "read unavailable stock")
                })?;
                return Err(AppError::InsufficientStockDetails {
                    fields: std::collections::BTreeMap::from([(
                        item.name_snapshot,
                        format!(
                            "Available: {available}; required: {}",
                            item.quantity
                        ),
                    )]),
                });
            }
            sqlx::query(
                "INSERT INTO inventory_movements(warehouse_id, product_id, order_id, kind, delta) \
                    VALUES (?, ?, ?, 'order_confirm', ?)")
                .bind(warehouse_id)
                .bind(item.product_id)
                .bind(order_id)
                .bind(-item.quantity)
                .execute(&mut *tx)
                .await
                .map_err(|e| transition_db_error(e, "record order confirmation"))?;
        }
    } else if status == "confirmed" {
        let items = read_items(&mut tx, order_id).await?;
        for item in items {
            let current: Option<i64> = sqlx::query_scalar(
                "SELECT quantity FROM inventory_balances WHERE warehouse_id = ? AND product_id = ?",
            )
            .bind(warehouse_id)
            .bind(item.product_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| transition_db_error(e, "load inventory for cancellation"))?;
            let current = current.ok_or_else(|| {
                internal_error(
                    "cancel confirmed order",
                    std::io::Error::other(
                        "confirmed inventory balance missing",
                    ),
                )
            })?;
            let next = current
                .checked_add(item.quantity)
                .ok_or(AppError::InventoryCapacityExceeded)?;
            sqlx::query(
                "UPDATE inventory_balances \
                SET quantity = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
                WHERE warehouse_id = ? AND product_id = ?")
                .bind(next)
                .bind(warehouse_id)
                .bind(item.product_id)
                .execute(&mut *tx)
                .await
                .map_err(|e| transition_db_error(e, "restore inventory"))?;
            sqlx::query("INSERT INTO inventory_movements(warehouse_id, product_id, order_id, kind, delta) \
                            VALUES (?, ?, ?, 'order_cancel', ?)")
                .bind(warehouse_id)
                .bind(item.product_id)
                .bind(order_id)
                .bind(item.quantity)
                .execute(&mut *tx)
                .await
                .map_err(|e| transition_db_error(e, "record order cancellation"))?;
        }
    }
    let next_status = if confirm { "confirmed" } else { "cancelled" };
    sqlx::query("UPDATE orders \
                    SET status = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') \
                    WHERE id = ?")
        .bind(next_status)
        .bind(order_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| transition_db_error(e, "update order state"))?;
    tx.commit()
        .await
        .map_err(|e| transition_db_error(e, "commit order transition"))?;
    detail(pool, order_id).await
}

fn transition_db_error(error: sqlx::Error, context: &'static str) -> AppError {
    crate::db_error::map_sqlx_error(
        error,
        crate::db_error::DbOperation::Query,
        context,
    )
}
