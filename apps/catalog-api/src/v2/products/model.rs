//! Re-export shared products contracts at the backend module path.

pub use crate::shared::domain::products::{
    ProductInput as ProductInputDto, ValidatedProduct as ValidatedProductInput,
};
pub use crate::shared::models::products::{
    ProductListQuery, ProductPage, ProductResponse, ProductRow, ProductTag,
    ProductTagRow,
};
