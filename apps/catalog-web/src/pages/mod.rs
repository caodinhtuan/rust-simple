//! Page entry points, grouped by Catalog object or operational workflow.
//!
//! Standard resources pass their own configuration to the shared CRUD renderer;
//! workflows with different behavior (orders, inventory, product tags) use their
//! dedicated Leptos components.

pub(crate) mod addresses;
pub(crate) mod brands;
pub(crate) mod categories;
pub(crate) mod crud;
pub(crate) mod customers;
pub(crate) mod inventory;
pub(crate) mod orders;
#[cfg(feature = "lab")]
pub(crate) mod performance;
pub(crate) mod products;
#[cfg(feature = "lab")]
pub(crate) mod source;
pub(crate) mod tags;
pub(crate) mod warehouses;
