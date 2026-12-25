//! Database-independent API contracts, utilities, and server infrastructure.

pub mod config;
pub mod cors;
pub mod domain;
pub mod error;
pub mod learning;
pub mod models;
pub mod openapi;
pub(crate) mod order_creation;
#[cfg(feature = "sqlite")]
pub use crate::v1::order_edit;
#[cfg(all(feature = "postgres", not(feature = "sqlite")))]
pub use crate::v2::order_edit;
pub mod pagination;
pub mod ports;
pub(crate) mod product_writes;
pub(crate) mod tag_writes;
#[cfg(feature = "sqlite")]
pub use crate::v1::product_reads as products;
#[cfg(all(feature = "postgres", not(feature = "sqlite")))]
pub use crate::v2::product_reads as products;
pub mod server;
pub mod validation;

#[cfg(feature = "sqlite")]
pub use crate::v1::read_models;
#[cfg(feature = "sqlite")]
pub use crate::v1::reset;
#[cfg(all(feature = "postgres", not(feature = "sqlite")))]
pub use crate::v2::read_models;
#[cfg(all(feature = "postgres", not(feature = "sqlite")))]
pub use crate::v2::reset;
