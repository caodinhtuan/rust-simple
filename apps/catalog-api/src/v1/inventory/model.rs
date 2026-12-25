//! Re-export shared inventory contracts at the backend module path.

pub use crate::shared::models::inventory::{
    AdjustmentInput, Balance, BalancePage, InventoryQuery, Movement,
    MovementPage, MovementQuery,
};
