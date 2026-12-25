//! Re-export shared products contracts at the backend module path.

pub use crate::shared::domain::products::{
    ProductInput, ProductStatus, ValidatedProduct,
};
pub use crate::shared::models::products::{
    ProductListQuery, ProductPage, ProductResponse, ProductRow, ProductTag,
    ProductTagRow,
};
