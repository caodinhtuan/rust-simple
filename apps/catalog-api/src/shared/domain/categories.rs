//! Category input normalization and validation shared by API versions.

use crate::AppError;
use serde::Deserialize;

/// Database-independent category data returned by repository implementations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryRecord {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CategoryInput {
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ValidatedCategory {
    pub name: String,
    pub description: Option<String>,
}

impl CategoryInput {
    pub fn validate(self) -> Result<ValidatedCategory, AppError> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(AppError::validation_field(
                "name",
                "must not be blank",
            ));
        }
        if name.chars().count() > 100 {
            return Err(AppError::validation_field(
                "name",
                "must contain at most 100 characters",
            ));
        }
        if self
            .description
            .as_ref()
            .is_some_and(|description| description.chars().count() > 1000)
        {
            return Err(AppError::validation_field(
                "description",
                "must contain at most 1000 characters",
            ));
        }
        Ok(ValidatedCategory {
            name: name.to_owned(),
            description: self.description,
        })
    }
}
