//! PostgreSQL SQLSTATE classification for the shared public error contract.

use crate::{AppError, internal_error};
use sqlx::Error as SqlxError;

#[derive(Clone, Copy)]
pub enum DbOperation {
    Query,
    Write,
    Delete,
}

pub fn map_sqlx_error(
    error: SqlxError,
    operation: DbOperation,
    context: &'static str,
) -> AppError {
    if matches!(error, SqlxError::PoolTimedOut | SqlxError::PoolClosed) {
        return AppError::DatabaseBusy;
    }
    let sqlstate = error
        .as_database_error()
        .and_then(|database_error| database_error.code())
        .map(|code| code.into_owned());
    if let Some(public_error) =
        error_for_sqlstate(sqlstate.as_deref(), operation)
    {
        return public_error;
    }
    internal_error(context, error)
}

fn error_for_sqlstate(
    sqlstate: Option<&str>,
    operation: DbOperation,
) -> Option<AppError> {
    match sqlstate {
        Some("40001" | "40P01" | "55P03") => Some(AppError::DatabaseBusy),
        Some("23505") if matches!(operation, DbOperation::Write) => {
            Some(AppError::Conflict)
        }
        Some("23503")
            if matches!(
                operation,
                DbOperation::Write | DbOperation::Delete
            ) =>
        {
            Some(AppError::Conflict)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{DbOperation, error_for_sqlstate};
    use crate::AppError;

    #[test]
    fn maps_postgres_conflict_and_transient_sqlstates() {
        assert!(matches!(
            error_for_sqlstate(Some("23505"), DbOperation::Write),
            Some(AppError::Conflict)
        ));
        assert!(matches!(
            error_for_sqlstate(Some("23503"), DbOperation::Delete),
            Some(AppError::Conflict)
        ));
        for code in ["40001", "40P01", "55P03"] {
            assert!(matches!(
                error_for_sqlstate(Some(code), DbOperation::Write),
                Some(AppError::DatabaseBusy)
            ));
        }
        assert!(
            error_for_sqlstate(Some("23505"), DbOperation::Query).is_none()
        );
        assert!(
            error_for_sqlstate(Some("08006"), DbOperation::Query).is_none()
        );
    }
}
