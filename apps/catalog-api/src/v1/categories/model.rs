//! Request DTO và dữ liệu đã validation; không phải database row.

use serde::Serialize;

pub use crate::shared::domain::categories::{CategoryInput, ValidatedCategory};
#[derive(Debug, sqlx::FromRow)]
pub struct CategoryRow {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct CategoryResponse {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<CategoryRow> for CategoryResponse {
    fn from(row: CategoryRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            description: row.description,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

impl From<crate::shared::domain::categories::CategoryRecord>
    for CategoryResponse
{
    fn from(record: crate::shared::domain::categories::CategoryRecord) -> Self {
        Self {
            id: record.id,
            name: record.name,
            description: record.description,
            created_at: record.created_at,
            updated_at: record.updated_at,
        }
    }
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct CategoryPage {
    pub data: Vec<CategoryResponse>,
    pub pagination: crate::pagination::PaginationMeta,
}

#[derive(Debug, serde::Deserialize, utoipa::ToSchema)]
pub struct CategoryListQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
    pub q: Option<String>,
}
