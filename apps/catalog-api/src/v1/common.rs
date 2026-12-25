//! Helpers shared by API resource handlers.

use crate::{AppError, internal_error};
use sqlx::SqlitePool;

pub(crate) use crate::shared::validation::positive_id;

/// Database tables whose existence checks are shared across API resources.
#[derive(Clone, Copy)]
pub(crate) enum ExistingResource {
    Customer,
    Warehouse,
}

/// Return `NotFound` when a referenced resource does not exist.
pub(crate) async fn require_resource(
    pool: &SqlitePool,
    resource: ExistingResource,
    id: i64,
    context: &'static str,
) -> Result<(), AppError> {
    let query = match resource {
        ExistingResource::Customer => {
            "SELECT EXISTS(SELECT 1 FROM customers WHERE id = ?)"
        }
        ExistingResource::Warehouse => {
            "SELECT EXISTS(SELECT 1 FROM warehouses WHERE id = ?)"
        }
    };
    let exists: bool = sqlx::query_scalar(query)
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(|error| internal_error(context, error))?;

    if exists { Ok(()) } else { Err(AppError::NotFound) }
}
