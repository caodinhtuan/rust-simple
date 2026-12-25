//! Shared inventory contracts for SQLite and PostgreSQL.

use crate::pagination::PaginationMeta;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AdjustmentInput {
    pub product_id: i64,
    pub delta: i64,
    pub idempotency_key: String,
}

impl AdjustmentInput {
    pub fn validate(self) -> Result<Self, crate::AppError> {
        if self.product_id <= 0 {
            return Err(crate::AppError::validation_field(
                "product_id",
                "must be positive",
            ));
        }
        if self.delta == 0 {
            return Err(crate::AppError::validation_field(
                "delta",
                "must not be zero",
            ));
        }
        if !(1..=100).contains(&self.idempotency_key.len())
            || !self.idempotency_key.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
            })
        {
            return Err(crate::AppError::validation_field(
                "idempotency_key",
                "must be 1 to 100 ASCII letters, digits, hyphens, or underscores",
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct Movement {
    pub id: i64,
    pub warehouse_id: i64,
    pub product_id: i64,
    pub order_id: Option<i64>,
    pub kind: String,
    pub delta: i64,
    pub idempotency_key: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct Balance {
    pub warehouse_id: i64,
    pub product_id: i64,
    pub quantity: i64,
    pub updated_at: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct InventoryQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    /// Limit balances and their totals to one product, including products with no stock.
    pub product_id: Option<i64>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct MovementQuery {
    /// Return the newest ledger entries first; default preserves ascending API order.
    #[serde(default)]
    pub newest_first: bool,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub product_id: Option<i64>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct BalancePage {
    /// Sum across the entire warehouse, independent of pagination.
    pub total_quantity: i64,
    pub data: Vec<Balance>,
    pub pagination: PaginationMeta,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct MovementPage {
    pub data: Vec<Movement>,
    pub pagination: PaginationMeta,
}
