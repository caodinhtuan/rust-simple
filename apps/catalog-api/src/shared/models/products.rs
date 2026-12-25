//! Shared products contracts for SQLite and PostgreSQL.

use crate::{
    pagination::PaginationMeta, shared::domain::products::ProductStatus,
};
use serde::Deserialize;

#[derive(Debug, sqlx::FromRow)]
pub struct ProductRow {
    pub id: i64,
    pub category_id: i64,
    pub brand_id: Option<i64>,
    pub sku: String,
    pub name: String,
    pub price_vnd: i64,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, sqlx::FromRow)]
pub struct ProductTagRow {
    pub product_id: i64,
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, utoipa::ToSchema)]
pub struct ProductTag {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ProductResponse {
    pub id: i64,
    pub category_id: i64,
    pub brand_id: Option<i64>,
    pub sku: String,
    pub name: String,
    pub price_vnd: i64,
    pub status: String,
    pub tags: Vec<ProductTag>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<ProductRow> for ProductResponse {
    fn from(row: ProductRow) -> Self {
        Self {
            id: row.id,
            category_id: row.category_id,
            brand_id: row.brand_id,
            sku: row.sku,
            name: row.name,
            price_vnd: row.price_vnd,
            status: row.status,
            tags: Vec::new(),
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(Debug, serde::Serialize, utoipa::ToSchema)]
pub struct ProductPage {
    pub data: Vec<ProductResponse>,
    pub pagination: PaginationMeta,
}

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProductListQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub q: Option<String>,
    pub category_id: Option<i64>,
    pub status: Option<ProductStatus>,
}
