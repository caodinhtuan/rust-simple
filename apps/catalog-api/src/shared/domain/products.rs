//! Database-independent product input validation and domain types.

use crate::AppError;
use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum ProductStatus {
    Active,
    Inactive,
}

impl ProductStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Inactive => "inactive",
        }
    }
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ProductInput {
    pub category_id: i64,
    #[serde(default)]
    pub brand_id: Option<i64>,
    pub sku: String,
    pub name: String,
    pub price_vnd: i64,
    pub status: ProductStatus,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ValidatedProduct {
    pub category_id: i64,
    pub brand_id: Option<i64>,
    pub sku: String,
    pub name: String,
    pub price_vnd: i64,
    pub status: ProductStatus,
}

impl ProductInput {
    pub fn validate(self) -> Result<ValidatedProduct, AppError> {
        if self.category_id <= 0 {
            return Err(AppError::validation_field(
                "category_id",
                "must be a positive integer",
            ));
        }
        if self.brand_id.is_some_and(|brand_id| brand_id <= 0) {
            return Err(AppError::validation_field(
                "brand_id",
                "must be a positive integer",
            ));
        }
        let sku = self.sku.trim().to_ascii_uppercase();
        if !(3..=32).contains(&sku.len())
            || !sku.bytes().all(|byte| {
                byte.is_ascii_uppercase()
                    || byte.is_ascii_digit()
                    || byte == b'-'
            })
        {
            return Err(AppError::validation_field(
                "sku",
                "must contain 3 to 32 ASCII letters, digits, or hyphens",
            ));
        }
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 200 {
            return Err(AppError::validation_field(
                "name",
                "must contain 1 to 200 characters",
            ));
        }
        if self.price_vnd < 0 {
            return Err(AppError::validation_field(
                "price_vnd",
                "must be a non-negative integer",
            ));
        }
        Ok(ValidatedProduct {
            category_id: self.category_id,
            brand_id: self.brand_id,
            sku,
            name: name.to_owned(),
            price_vnd: self.price_vnd,
            status: self.status,
        })
    }
}
