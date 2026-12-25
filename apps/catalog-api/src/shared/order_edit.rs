// Instantiated once per backend to keep typed SQL pools and transactions.
macro_rules! implementation {
    ($sqlite:meta, $postgres:meta) => {
// Atomic draft line replacement. Uses the same order lock as lifecycle commands.
use crate::{AppError, internal_error, shared::validation::positive_id};
use axum::{
    Json,
    extract::{
        Path, State,
        rejection::{JsonRejection, PathRejection},
    },
};
use serde::Deserialize;
use sqlx::QueryBuilder;
use std::collections::{HashMap, HashSet};

#[cfg($sqlite)]
use crate::v1::{
    app::AppState,
    orders::model::{OrderDetail, OrderItem, OrderRow},
};
#[cfg($postgres)]
use crate::v2::{
    app::AppState,
    orders::model::{OrderDetail, OrderItem, OrderRow},
};
#[cfg($sqlite)]
type Database = sqlx::Sqlite;
#[cfg($postgres)]
type Database = sqlx::Postgres;

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OrderItemsInput {
    pub items: Vec<EditOrderItem>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateOrderInput {
    pub customer_id: i64,
    pub warehouse_id: i64,
    /// Omit to preserve the saved shipping snapshot when customer is unchanged.
    pub address_id: Option<i64>,
    pub items: Vec<EditOrderItem>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EditOrderItem {
    pub product_id: i64,
    pub quantity: i64,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ItemQuantityInput {
    pub quantity: i64,
}

enum Edit {
    Replace(OrderItemsInput),
    Order(UpdateOrderInput),
    Quantity { product_id: i64, quantity: i64 },
}

fn validate(items: &[EditOrderItem]) -> Result<(), AppError> {
    if items.is_empty() || items.len() > 100 {
        return Err(AppError::validation_field(
            "items",
            "must contain 1 to 100 items",
        ));
    }
    let mut ids = HashSet::new();
    for (index, item) in items.iter().enumerate() {
        if item.product_id <= 0 {
            return Err(AppError::validation_field(
                &format!("items.{index}.product_id"),
                "must be positive",
            ));
        }
        if !(1..=10_000).contains(&item.quantity) {
            return Err(AppError::validation_field(
                &format!("items.{index}.quantity"),
                "must be 1 to 10000",
            ));
        }
        if !ids.insert(item.product_id) {
            return Err(AppError::validation_field(
                "items",
                "duplicate product IDs are not allowed",
            ));
        }
    }
    Ok(())
}

#[derive(sqlx::FromRow)]
struct Product {
    id: i64,
    sku: String,
    name: String,
    price_vnd: i64,
    status: String,
}

#[utoipa::path(
    put, path = "/api/v1/orders/{id}/items",
    params(("id" = i64, Path)),
    request_body = OrderItemsInput,
    responses(
        (status = 200, body = OrderDetail),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "orders"
)]
pub async fn replace_items(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<OrderItemsInput>, JsonRejection>,
) -> Result<Json<OrderDetail>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(input) = body.map_err(AppError::from)?;
    edit(&state.pool, id, Edit::Replace(input)).await.map(Json)
}

#[utoipa::path(
    put,
    path = "/api/v1/orders/{id}",
    params(("id" = i64, Path)),
    request_body = UpdateOrderInput,
    responses(
        (status = 200, body = OrderDetail),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "orders"
)]
pub async fn update_order(
    State(state): State<AppState>,
    path: Result<Path<i64>, PathRejection>,
    body: Result<Json<UpdateOrderInput>, JsonRejection>,
) -> Result<Json<OrderDetail>, AppError> {
    let Path(id) = path.map_err(AppError::from)?;
    positive_id(id)?;
    let Json(input) = body.map_err(AppError::from)?;
    edit(&state.pool, id, Edit::Order(input)).await.map(Json)
}

#[utoipa::path(
    patch, path = "/api/v1/orders/{id}/items/{product_id}",
    params(("id" = i64, Path), ("product_id" = i64, Path)),
    request_body = ItemQuantityInput,
    responses(
        (status = 200, body = OrderDetail),
        (status = 404, body = crate::error::ApiErrorResponse),
        (status = 409, body = crate::error::ApiErrorResponse),
        (status = 422, body = crate::error::ApiErrorResponse)
    ),
    tag = "orders"
)]
pub async fn update_quantity(
    State(state): State<AppState>,
    path: Result<Path<(i64, i64)>, PathRejection>,
    body: Result<Json<ItemQuantityInput>, JsonRejection>,
) -> Result<Json<OrderDetail>, AppError> {
    let Path((id, product_id)) = path.map_err(AppError::from)?;
    positive_id(id)?;
    positive_id(product_id)?;
    let Json(input) = body.map_err(AppError::from)?;
    if !(1..=10_000).contains(&input.quantity) {
        return Err(AppError::validation_field("quantity", "must be 1 to 10000"));
    }
    edit(
        &state.pool,
        id,
        Edit::Quantity {
            product_id,
            quantity: input.quantity,
        },
    )
    .await
    .map(Json)
}

async fn edit(
    pool: &sqlx::Pool<Database>,
    id: i64,
    command: Edit,
) -> Result<OrderDetail, AppError> {
    match &command {
        Edit::Replace(input) => validate(&input.items)?,
        Edit::Order(input) => validate(&input.items)?,
        Edit::Quantity { .. } => {}
    }
    #[cfg($sqlite)]
    let transaction = pool.begin_with("BEGIN IMMEDIATE").await;
    #[cfg($postgres)]
    let transaction = pool.begin().await;
    let mut tx = transaction.map_err(|e| internal_error("begin order edit", e))?;
    let mut lock = QueryBuilder::<Database>::new(
        "SELECT status, customer_id, warehouse_id FROM orders WHERE id = ",
    );
    lock.push_bind(id);
    #[cfg($postgres)]
    lock.push(" FOR UPDATE");
    let (status, current_customer, current_warehouse) = lock
        .build_query_as::<(String, i64, i64)>()
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| internal_error("lock editable order", e))?
        .ok_or(AppError::NotFound)?;
    if status != "draft" {
        return Err(AppError::InvalidOrderState);
    }
    let details = if let Edit::Order(input) = &command {
        Some(prepare_details(&mut tx, input, current_customer, current_warehouse).await?)
    } else {
        None
    };
    let mut previous_query = QueryBuilder::<Database>::new(
        "SELECT order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity, created_at \
         FROM order_items WHERE order_id = ",
    );
    let previous = previous_query
        .push_bind(id)
        .build_query_as::<OrderItem>()
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| internal_error("read draft snapshots", e))?
        .into_iter()
        .map(|item| (item.product_id, item))
        .collect::<HashMap<_, _>>();

    let input = match command {
        Edit::Replace(input) => input,
        Edit::Order(input) => OrderItemsInput { items: input.items },
        Edit::Quantity {
            product_id,
            quantity,
        } => {
            if !previous.contains_key(&product_id) {
                return Err(AppError::NotFound);
            }
            OrderItemsInput {
                items: previous
                    .values()
                    .map(|item| EditOrderItem {
                        product_id: item.product_id,
                        quantity: if item.product_id == product_id {
                            quantity
                        } else {
                            item.quantity
                        },
                    })
                    .collect(),
            }
        }
    };

    let mut products_query = QueryBuilder::<Database>::new(
        "SELECT id, sku, name, price_vnd, status FROM products WHERE id IN (",
    );
    let mut ids = products_query.separated(", ");
    for item in &input.items {
        ids.push_bind(item.product_id);
    }
    ids.push_unseparated(")");
    let products = products_query
        .build_query_as::<Product>()
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| internal_error("load draft products", e))?
        .into_iter()
        .map(|product| (product.id, product))
        .collect::<HashMap<_, _>>();
    let mut total = 0_i64;
    let mut snapshots = Vec::new();
    for (index, item) in input.items.iter().enumerate() {
        // Retained products keep the price/name/SKU frozen when first added.
        let (sku, name, price) = if let Some(old) = previous.get(&item.product_id) {
            (
                old.sku_snapshot.clone(),
                old.name_snapshot.clone(),
                old.unit_price_vnd,
            )
        } else {
            let product = products
                .get(&item.product_id)
                .filter(|p| p.status == "active")
                .ok_or_else(|| {
                    AppError::validation_field(
                        &format!("items.{index}.product_id"),
                        "must reference an active product",
                    )
                })?;
            (product.sku.clone(), product.name.clone(), product.price_vnd)
        };
        total = price
            .checked_mul(item.quantity)
            .and_then(|line| total.checked_add(line))
            .ok_or_else(|| AppError::validation_field("items", "total would overflow"))?;
        snapshots.push((item.product_id, sku, name, price, item.quantity));
    }
    let mut remove = QueryBuilder::<Database>::new("DELETE FROM order_items WHERE order_id = ");
    remove.push_bind(id).push(" AND product_id NOT IN (");
    let mut ids = remove.separated(", ");
    for item in &input.items {
        ids.push_bind(item.product_id);
    }
    ids.push_unseparated(")");
    remove
        .build()
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error("remove draft items", e))?;
    let mut insert = QueryBuilder::<Database>::new(
        "INSERT INTO order_items(order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity) ",
    );
    insert.push_values(
        &snapshots,
        |mut row, (product, sku, name, price, quantity)| {
            row.push_bind(id)
                .push_bind(*product)
                .push_bind(sku)
                .push_bind(name)
                .push_bind(*price)
                .push_bind(*quantity);
        },
    );
    insert.push(" ON CONFLICT(order_id, product_id) DO UPDATE SET quantity = excluded.quantity");
    insert
        .build()
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error("save draft items", e))?;
    let mut update = QueryBuilder::<Database>::new("UPDATE orders SET total_vnd = ");
    update.push_bind(total);
    if let Some(details) = details {
        update
            .push(", customer_id = ")
            .push_bind(details.customer_id)
            .push(", warehouse_id = ")
            .push_bind(details.warehouse_id);
        if details.customer_id != current_customer {
            update
                .push(", customer_name_snapshot = (SELECT full_name FROM customers WHERE id = ")
                .push_bind(details.customer_id)
                .push(")");
        }
        if let Some((recipient, phone, address, city)) = details.shipping {
            update
                .push(", recipient_name = ")
                .push_bind(recipient)
                .push(", phone = ")
                .push_bind(phone)
                .push(", address_line = ")
                .push_bind(address)
                .push(", city = ")
                .push_bind(city);
        }
    }
    #[cfg($sqlite)]
    update.push(", updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')");
    #[cfg($postgres)]
    update.push(", updated_at = to_char(CURRENT_TIMESTAMP AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')");
    update.push(" WHERE id = ").push_bind(id);
    update
        .build()
        .execute(&mut *tx)
        .await
        .map_err(|e| internal_error("update draft total", e))?;
    let mut order_query = QueryBuilder::<Database>::new(
        "SELECT id, customer_id, warehouse_id, status, total_vnd, recipient_name, phone, address_line, city, \
         created_at, updated_at, customer_name_snapshot FROM orders WHERE id = ",
    );
    let order = order_query
        .push_bind(id)
        .build_query_as::<OrderRow>()
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| internal_error("read edited order", e))?;
    let mut items_query = QueryBuilder::<Database>::new(
        "SELECT order_id, product_id, sku_snapshot, name_snapshot, unit_price_vnd, quantity, created_at \
         FROM order_items WHERE order_id = ",
    );
    let items = items_query
        .push_bind(id)
        .push(" ORDER BY product_id")
        .build_query_as::<OrderItem>()
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| internal_error("read edited items", e))?;
    tx.commit()
        .await
        .map_err(|e| internal_error("commit order edit", e))?;
    Ok(OrderDetail { order, items })
}

struct OrderDetails {
    customer_id: i64,
    warehouse_id: i64,
    shipping: Option<(String, String, String, String)>,
}

async fn prepare_details(
    tx: &mut sqlx::Transaction<'_, Database>,
    input: &UpdateOrderInput,
    current_customer: i64,
    current_warehouse: i64,
) -> Result<OrderDetails, AppError> {
    for (table, field, id, previous) in [
        (
            "customers",
            "customer_id",
            input.customer_id,
            current_customer,
        ),
        (
            "warehouses",
            "warehouse_id",
            input.warehouse_id,
            current_warehouse,
        ),
    ] {
        if id <= 0 {
            return Err(AppError::validation_field(field, "must be positive"));
        }
        if id == previous {
            continue;
        }
        let mut query = QueryBuilder::<Database>::new("SELECT status FROM ");
        query.push(table).push(" WHERE id = ").push_bind(id);
        let status = query
            .build_query_scalar::<String>()
            .fetch_optional(&mut **tx)
            .await
            .map_err(|e| internal_error("validate draft references", e))?;
        if status.as_deref() != Some("active") {
            return Err(AppError::validation_field(
                field,
                "must reference an active record",
            ));
        }
    }
    if input.customer_id != current_customer && input.address_id.is_none() {
        return Err(AppError::validation_field(
            "address_id",
            "must belong to this customer",
        ));
    }
    let shipping = if let Some(address_id) = input.address_id {
        let mut query = QueryBuilder::<Database>::new(
            "SELECT recipient_name, phone, address_line, city FROM customer_addresses WHERE id = ",
        );
        let address = query
            .push_bind(address_id)
            .push(" AND customer_id = ")
            .push_bind(input.customer_id)
            .build_query_as::<(String, String, String, String)>()
            .fetch_optional(&mut **tx)
            .await
            .map_err(|e| internal_error("read draft shipping address", e))?;
        Some(address.ok_or_else(|| {
            AppError::validation_field("address_id", "must belong to this customer")
        })?)
    } else {
        None
    };
    Ok(OrderDetails {
        customer_id: input.customer_id,
        warehouse_id: input.warehouse_id,
        shipping,
    })
}

    };
}
