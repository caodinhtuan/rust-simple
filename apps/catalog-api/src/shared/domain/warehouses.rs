//! Shared warehouse input normalization and validation.

use crate::AppError;
use serde::Deserialize;

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct WarehouseInput {
    pub code: String,
    pub name: String,
    pub status: String,
}

impl WarehouseInput {
    pub fn validate(self) -> Result<Self, AppError> {
        let code = self.code.trim().to_ascii_uppercase();
        let name = self.name.trim();
        if !(3..=32).contains(&code.len())
            || !code.bytes().all(|b| {
                b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-'
            })
        {
            return Err(AppError::validation_field(
                "code",
                "must contain 3 to 32 ASCII letters, digits, or hyphens",
            ));
        }
        if name.is_empty() || name.chars().count() > 100 {
            return Err(AppError::validation_field(
                "name",
                "must contain 1 to 100 characters",
            ));
        }
        if !matches!(self.status.as_str(), "active" | "inactive") {
            return Err(AppError::validation_field(
                "status",
                "must be active or inactive",
            ));
        }
        Ok(Self { code, name: name.to_owned(), status: self.status })
    }
}
