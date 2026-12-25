//! Shared orders contracts for SQLite and PostgreSQL.

use crate::pagination::PaginationMeta;
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateOrderInput {
    pub customer_id: i64,
    pub warehouse_id: i64,
    pub address_id: i64,
    pub items: Vec<OrderItemInput>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OrderItemInput {
    pub product_id: i64,
    pub quantity: i64,
}

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct OrderRow {
    #[sqlx(default)]
    pub customer_name: Option<String>,
    #[sqlx(default)]
    pub customer_name_snapshot: Option<String>,
    #[sqlx(default)]
    pub warehouse_name: Option<String>,
    pub id: i64,
    pub customer_id: i64,
    pub warehouse_id: i64,
    pub status: String,
    pub total_vnd: i64,
    pub recipient_name: String,
    pub phone: String,
    pub address_line: String,
    pub city: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct OrderItem {
    pub order_id: i64,
    pub product_id: i64,
    pub sku_snapshot: String,
    pub name_snapshot: String,
    pub unit_price_vnd: i64,
    pub quantity: i64,
    pub created_at: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct OrderDetail {
    #[serde(flatten)]
    pub order: OrderRow,
    pub items: Vec<OrderItem>,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct OrderPage {
    pub data: Vec<OrderListRow>,
    pub pagination: PaginationMeta,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct OrderListRow {
    pub id: i64,
    pub status: String,
    pub total_vnd: i64,
    pub created_at: String,
    pub customer_name: Option<String>,
    pub warehouse_name: Option<String>,
    pub stock_status: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct OrderListItem {
    pub order_id: i64,
    pub product_id: i64,
    pub sku_snapshot: String,
    pub name_snapshot: String,
    pub quantity: i64,
    pub available_quantity: i64,
}

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct OrderQuery {
    pub q: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub customer_id: Option<i64>,
    pub status: Option<String>,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EmptyCommand {}
