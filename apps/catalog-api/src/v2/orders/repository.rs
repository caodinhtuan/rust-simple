use super::model::{
    CreateOrderInput, OrderDetail, OrderItem, OrderListRow, OrderQuery,
    OrderRow,
};
use crate::shared::order_creation::{ProductSnapshot, snapshot_lines};
use crate::{
    AppError, internal_error,
    shared::pagination::Pagination,
    v2::db_error::{self, DbOperation},
};
use sqlx::{PgPool, Postgres, QueryBuilder, Transaction};
use std::collections::HashSet;

pub async fn create(
    pool: &PgPool,
    input: CreateOrderInput,
) -> Result<OrderDetail, AppError> {
    validate_input(&input)?;
    let mut transaction = pool
        .begin()
        .await
        .map_err(|error| internal_error("begin order creation", error))?;

    let customer_status: Option<String> =
        sqlx::query_scalar("SELECT status FROM customers WHERE id = $1")
            .bind(input.customer_id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|error| internal_error("load order customer", error))?;
    match customer_status.as_deref() {
        None => {
            return Err(AppError::validation_field(
                "customer_id",
                "must reference an existing customer",
            ));
        }
        Some("active") => {}
        Some(_) => {
            return Err(AppError::validation_field(
                "customer_id",
                "customer must be active",
            ));
        }
    }
    let warehouse_status: Option<String> =
        sqlx::query_scalar("SELECT status FROM warehouses WHERE id = $1")
            .bind(input.warehouse_id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(|error| internal_error("load order warehouse", error))?;
    match warehouse_status.as_deref() {
        None => {
            return Err(AppError::validation_field(
                "warehouse_id",
                "must reference an existing warehouse",
            ));
        }
        Some("active") => {}
        Some(_) => {
            return Err(AppError::validation_field(
                "warehouse_id",
                "warehouse must be active",
            ));
        }
    }
    let address: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT recipient_name, phone, address_line, city \
            FROM customer_addresses \
            WHERE customer_id = $1 AND id = $2",
    )
    .bind(input.customer_id)
    .bind(input.address_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| internal_error("load order address", error))?;
    let (recipient_name, phone, address_line, city) =
        address.ok_or_else(|| {
            AppError::validation_field(
                "address_id",
                "must belong to this customer",
            )
        })?;

    let mut products_query = QueryBuilder::<Postgres>::new(
        "SELECT id, sku, name, price_vnd, status FROM products WHERE id IN (",
    );
    let mut separated = products_query.separated(", ");
    for item in &input.items {
        separated.push_bind(item.product_id);
    }
    separated.push_unseparated(")");
    let products = products_query
        .build_query_as::<ProductSnapshot>()
        .fetch_all(&mut *transaction)
        .await
        .map_err(|error| internal_error("load order products", error))?;
    let (snapshots, total) = snapshot_lines(&input.items, products)?;

    let order = sqlx::query_as::<_, OrderRow>(
        "INSERT INTO orders(customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, customer_name_snapshot) \
         VALUES ($1, $2, 'draft', $3, $4, $5, $6, $7, (SELECT full_name FROM customers WHERE id = $1)) \
         RETURNING id, customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, created_at, updated_at, customer_name_snapshot"
    )
        .bind(input.customer_id)
        .bind(input.warehouse_id)
        .bind(total)
        .bind(recipient_name)
        .bind(phone)
        .bind(address_line)
        .bind(city)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|error| db_error::map_sqlx_error(error, DbOperation::Write, "insert order"))?;
    // At most 100 rows / 600 parameters, within both backends' bind limits.
    let mut items_query = QueryBuilder::<Postgres>::new(
        "INSERT INTO order_items(order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity) ",
    );
    items_query.push_values(
        &snapshots,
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
        .execute(&mut *transaction)
        .await
        .map_err(|error| {
            db_error::map_sqlx_error(
                error,
                DbOperation::Write,
                "insert order items",
            )
        })?;
    let items = read_items(&mut transaction, order.id).await?;
    transaction
        .commit()
        .await
        .map_err(|error| internal_error("commit order creation", error))?;
    Ok(OrderDetail { order, items })
}

fn validate_input(input: &CreateOrderInput) -> Result<(), AppError> {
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
    let mut product_ids = HashSet::with_capacity(input.items.len());
    for item in &input.items {
        if item.product_id <= 0 || !(1..=10_000).contains(&item.quantity) {
            return Err(AppError::validation_field(
                "items",
                "product IDs must be positive and quantity must be 1 to 10000",
            ));
        }
        if !product_ids.insert(item.product_id) {
            return Err(AppError::validation_field(
                "items",
                "duplicate product IDs are not allowed",
            ));
        }
    }
    Ok(())
}

async fn read_items(
    transaction: &mut Transaction<'_, Postgres>,
    order_id: i64,
) -> Result<Vec<OrderItem>, AppError> {
    sqlx::query_as::<_, OrderItem>(
        "SELECT order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity, created_at \
            FROM order_items \
            WHERE order_id = $1 ORDER BY product_id ASC"
        )
        .bind(order_id)
        .fetch_all(&mut **transaction)
        .await
        .map_err(|error| internal_error("load order items", error))
}

pub async fn detail(pool: &PgPool, id: i64) -> Result<OrderDetail, AppError> {
    let order = sqlx::query_as::<_, OrderRow>(
        "SELECT id, customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, created_at, updated_at, customer_name_snapshot \
            FROM orders \
            WHERE id = $1"
        )
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(|error| internal_error("load order", error))
        ?.ok_or(AppError::NotFound)?;
    let items = sqlx::query_as::<_, OrderItem>(
        "SELECT order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity, created_at \
            FROM order_items \
            WHERE order_id = $1 \
            ORDER BY product_id ASC"
        )
        .bind(id)
        .fetch_all(pool)
        .await
        .map_err(|error| internal_error("load order items", error))?;
    Ok(OrderDetail { order, items })
}

pub async fn list(
    pool: &PgPool,
    query: OrderQuery,
    page: &Pagination,
) -> Result<(Vec<OrderListRow>, i64), AppError> {
    crate::v2::read_models::orders(pool, query, page).await
}

pub async fn transition(
    pool: &PgPool,
    order_id: i64,
    confirm: bool,
) -> Result<OrderDetail, AppError> {
    let mut transaction = pool
        .begin()
        .await
        .map_err(|error| transition_error(error, "begin order transition"))?;
    let order: Option<(String, i64)> = sqlx::query_as(
        "SELECT status, warehouse_id FROM orders WHERE id = $1 FOR UPDATE",
    )
    .bind(order_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| transition_error(error, "lock order state"))?;
    let (status, warehouse_id) = order.ok_or(AppError::NotFound)?;
    if (confirm && status == "confirmed") || (!confirm && status == "cancelled")
    {
        transaction.commit().await.map_err(|error| {
            transition_error(error, "commit repeated order command")
        })?;
        return detail(pool, order_id).await;
    }
    if (confirm && status == "cancelled")
        || (!confirm && status != "draft" && status != "confirmed")
    {
        return Err(AppError::InvalidOrderState);
    }
    if confirm || status == "confirmed" {
        let items = read_items(&mut transaction, order_id).await?;
        for item in items {
            if confirm {
                let updated: Option<i64> = sqlx::query_scalar(
                    "UPDATE inventory_balances \
                        SET quantity = quantity - $1, \
                        updated_at = to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
                        WHERE warehouse_id = $2 AND product_id = $3 AND quantity >= $1 \
                        RETURNING quantity"
                    )
                    .bind(item.quantity)
                    .bind(warehouse_id)
                    .bind(item.product_id)
                    .fetch_optional(&mut *transaction)
                    .await
                    .map_err(|error| transition_error(error, "decrement inventory"))?;
                if updated.is_none() {
                    let available: i64 = sqlx::query_scalar(
                        "SELECT COALESCE((SELECT quantity \
                                                FROM inventory_balances \
                                                WHERE warehouse_id = $1 AND product_id = $2), 0)"
                    )
                        .bind(warehouse_id)
                        .bind(item.product_id)
                        .fetch_one(&mut *transaction)
                        .await
                        .map_err(|error| transition_error(error, "read unavailable stock"))?;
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
                    VALUES ($1, $2, $3, 'order_confirm', $4)"
                )
                    .bind(warehouse_id)
                    .bind(item.product_id)
                    .bind(order_id)
                    .bind(-item.quantity)
                    .execute(&mut *transaction)
                    .await
                    .map_err(|error| db_error::map_sqlx_error(error, DbOperation::Write, "record order confirmation"))?;
            } else {
                let current: Option<i64> = sqlx::query_scalar(
                    "SELECT quantity \
                        FROM inventory_balances \
                        WHERE warehouse_id = $1 AND product_id = $2 \
                        FOR UPDATE",
                )
                .bind(warehouse_id)
                .bind(item.product_id)
                .fetch_optional(&mut *transaction)
                .await
                .map_err(|error| {
                    transition_error(error, "lock inventory for cancellation")
                })?;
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
                            SET quantity = $1, \
                                updated_at = to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
                            WHERE warehouse_id = $2 AND product_id = $3"
                )
                    .bind(next)
                    .bind(warehouse_id)
                    .bind(item.product_id)
                    .execute(&mut *transaction)
                    .await
                    .map_err(|error| transition_error(error, "restore inventory"))?;
                sqlx::query(
                    "INSERT INTO inventory_movements(warehouse_id, product_id, order_id, kind, delta) \
                        VALUES ($1, $2, $3, 'order_cancel', $4)"
                    )
                    .bind(warehouse_id)
                    .bind(item.product_id)
                    .bind(order_id)
                    .bind(item.quantity)
                    .execute(&mut *transaction)
                    .await
                    .map_err(|error| db_error::map_sqlx_error(error, DbOperation::Write, "record order cancellation"))?;
            }
        }
    }
    let next_status = if confirm { "confirmed" } else { "cancelled" };
    sqlx::query(
        "UPDATE orders \
                SET status = $1, \
                updated_at = to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
                WHERE id = $2"
    )
        .bind(next_status)
        .bind(order_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| transition_error(error, "update order state"))?;
    transaction
        .commit()
        .await
        .map_err(|error| transition_error(error, "commit order transition"))?;
    detail(pool, order_id).await
}

fn transition_error(error: sqlx::Error, context: &'static str) -> AppError {
    db_error::map_sqlx_error(error, DbOperation::Query, context)
}
