//! Warehouse request and response types with boundary validation.

use crate::pagination::PaginationMeta;
use serde::{Deserialize, Serialize};

pub use crate::shared::domain::warehouses::WarehouseInput;

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct Warehouse {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct WarehouseQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub status: Option<String>,
    pub q: Option<String>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct WarehousePage {
    pub data: Vec<Warehouse>,
    pub pagination: PaginationMeta,
}
