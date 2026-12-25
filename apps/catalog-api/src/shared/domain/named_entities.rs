//! Shared input validation for named catalog resources such as brands and tags.

use crate::AppError;
use serde::Deserialize;

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NamedInput {
    pub name: String,
}

impl NamedInput {
    pub fn validate(self, max: usize) -> Result<String, AppError> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > max {
            return Err(AppError::validation_field(
                "name",
                "name length is invalid",
            ));
        }
        Ok(name.to_owned())
    }
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplaceTags {
    pub tag_ids: Vec<i64>,
}

impl ReplaceTags {
    pub fn validate(&self) -> Result<(), AppError> {
        let unique = self
            .tag_ids
            .iter()
            .collect::<std::collections::HashSet<_>>();
        if self.tag_ids.len() > 50
            || self.tag_ids.iter().any(|id| *id <= 0)
            || unique.len() != self.tag_ids.len()
        {
            return Err(AppError::validation_field(
                "tag_ids",
                "must contain at most 50 unique positive IDs",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, serde::Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct TagView {
    pub id: i64,
    pub name: String,
}
