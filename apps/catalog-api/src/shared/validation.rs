//! Pure validation helpers shared across API and persistence implementations.

use crate::AppError;

/// Reject identifiers that cannot refer to persisted database records.
pub fn positive_id(id: i64) -> Result<(), AppError> {
    if id > 0 { Ok(()) } else { Err(AppError::InvalidPath) }
}
