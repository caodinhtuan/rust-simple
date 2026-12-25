use crate::{
    pagination::PaginationMeta, shared::domain::warehouses::WarehouseInput,
};
use serde::{Deserialize, Serialize};

pub use crate::shared::domain::warehouses::WarehouseInput as Input;

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct WarehouseRow {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct WarehouseQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub status: Option<String>,
    pub q: Option<String>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct WarehousePage {
    pub data: Vec<WarehouseRow>,
    pub pagination: PaginationMeta,
}

pub type WarehouseInputDto = WarehouseInput;
