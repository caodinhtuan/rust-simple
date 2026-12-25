//! Bounded inventory pages. Warehouse totals come from SQL, never a partial page.
use crate::{
    api,
    models::{Page, PaginationMeta},
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
pub(super) struct BalancePage {
    pub data: Vec<Value>,
    pub pagination: PaginationMeta,
    pub total_quantity: i64,
}

#[derive(Clone, Copy)]
pub(super) struct InventoryPages {
    pub balance_page: u32,
    pub balance_size: u32,
    pub movement_page: u32,
    pub movement_size: u32,
}

pub(super) async fn load_inventory_snapshot(
    warehouse_id: &str,
    pages: InventoryPages,
    ticket: &crate::request_scope::Ticket,
) -> Result<(BalancePage, Page<Value>), String> {
    let balances_path = format!(
        "/warehouses/{warehouse_id}/inventory?page={}&per_page={}",
        pages.balance_page, pages.balance_size
    );
    let movements_path = format!(
        "/warehouses/{warehouse_id}/movements?page={}&per_page={}&newest_first=true",
        pages.movement_page, pages.movement_size
    );
    let (balances, movements) = futures_util::join!(
        api::get_for_scope::<BalancePage>(&balances_path, ticket),
        api::get_for_scope::<Page<Value>>(&movements_path, ticket),
    );
    let balances = balances?;
    let movements = movements?;
    Ok((balances, movements))
}
