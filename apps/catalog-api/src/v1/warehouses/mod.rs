//! Warehouse HTTP handlers and request/response models.

pub mod handlers;
pub mod model;

pub use handlers::{create, delete, detail, list, update};
pub use model::{Warehouse, WarehouseInput, WarehousePage, WarehouseQuery};
