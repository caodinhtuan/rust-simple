//! Database-independent validation and price snapshots for new order lines.
use crate::{AppError, shared::models::orders::OrderItemInput};
use std::collections::HashMap;

#[derive(sqlx::FromRow)]
pub(crate) struct ProductSnapshot {
    pub id: i64,
    pub sku: String,
    pub name: String,
    pub price_vnd: i64,
    pub status: String,
}

// Product ID, quantity, SKU, name, saved unit price.
pub(crate) type LineSnapshot = (i64, i64, String, String, i64);

pub(crate) fn snapshot_lines(
    items: &[OrderItemInput],
    products: Vec<ProductSnapshot>,
) -> Result<(Vec<LineSnapshot>, i64), AppError> {
    let products = products
        .into_iter()
        .map(|product| (product.id, product))
        .collect::<HashMap<_, _>>();
    let mut snapshots = Vec::with_capacity(items.len());
    let mut total = 0_i64;
    for item in items {
        let product = products.get(&item.product_id).ok_or_else(|| {
            AppError::validation_field("items", "all product IDs must exist")
        })?;
        if product.status != "active" {
            return Err(AppError::validation_field(
                "items",
                "all products must be active",
            ));
        }
        let line_total = product
            .price_vnd
            .checked_mul(item.quantity)
            .ok_or_else(|| {
                AppError::validation_field("items", "total would overflow")
            })?;
        total = total.checked_add(line_total).ok_or_else(|| {
            AppError::validation_field("items", "total would overflow")
        })?;
        snapshots.push((
            item.product_id,
            item.quantity,
            product.sku.clone(),
            product.name.clone(),
            product.price_vnd,
        ));
    }
    Ok((snapshots, total))
}
