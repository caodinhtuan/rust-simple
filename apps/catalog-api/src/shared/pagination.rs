use crate::AppError;
use serde::{Deserialize, Serialize};

pub const MAX_PER_PAGE: u32 = 150;

#[derive(Debug, Clone, Deserialize)]
pub struct PaginationQuery {
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Pagination {
    pub page: u32,
    pub per_page: u32,
}

impl PaginationQuery {
    pub fn validate(self) -> Result<Pagination, AppError> {
        Pagination::from_values(self.page, self.per_page)
    }
}

impl Pagination {
    pub fn from_values(
        page: Option<u32>,
        per_page: Option<u32>,
    ) -> Result<Self, AppError> {
        let page = page.unwrap_or(1);
        let per_page = per_page.unwrap_or(20);
        if !(1..=1_000_000).contains(&page)
            || !(1..=MAX_PER_PAGE).contains(&per_page)
        {
            return Err(AppError::InvalidQuery);
        }
        Ok(Self { page, per_page })
    }

    pub fn offset(&self) -> i64 {
        (i64::from(self.page) - 1) * i64::from(self.per_page)
    }

    pub fn metadata(&self, total: i64) -> PaginationMeta {
        PaginationMeta { page: self.page, per_page: self.per_page, total }
    }
}

pub fn escape_like_pattern(value: &str) -> String {
    let escaped = value
        .replace('!', "!!")
        .replace('%', "!%")
        .replace('_', "!_");
    format!("%{escaped}%")
}

#[derive(Debug, Clone, Serialize, utoipa::ToSchema)]
pub struct PaginationMeta {
    pub page: u32,
    pub per_page: u32,
    pub total: i64,
}
