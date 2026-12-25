//! Typed response boundaries for optimized admin reads.
use serde::Deserialize;
#[derive(Clone, Debug, Deserialize)]
pub struct Page<T> {
    pub data: Vec<T>,
    pub pagination: PaginationMeta,
}
#[derive(Clone, Debug, Deserialize)]
pub struct PaginationMeta {
    pub page: u32,
    pub per_page: u32,
    pub total: i64,
}
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct OrderSummary {
    pub id: i64,
    pub status: String,
    pub total_vnd: i64,
    pub created_at: String,
    pub customer_name: Option<String>,
    pub warehouse_name: Option<String>,
    #[serde(default)]
    pub stock_status: String,
    #[serde(default)]
    pub items: Vec<OrderListItem>,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct OrderListItem {
    pub product_id: i64,
    pub sku_snapshot: String,
    pub name_snapshot: String,
    pub quantity: i64,
    pub available_quantity: i64,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Metric {
    pub label: String,
    pub value: i64,
}
#[derive(Deserialize)]
pub struct DashboardSummary {
    pub orders: Vec<Metric>,
    pub products: Vec<Metric>,
    pub warehouses: Vec<Metric>,
    pub stock: Vec<Metric>,
}
