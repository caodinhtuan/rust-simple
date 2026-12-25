//! HTTP API, shared application state, and reusable helpers for the catalog service.
//!
//! The crate keeps transport concerns in handlers and route registration, while
//! feature modules own their request models and persistence operations.

pub mod shared;
#[cfg(feature = "sqlite")]
pub mod v1;
#[cfg(feature = "postgres")]
pub mod v2;

#[cfg(not(any(feature = "sqlite", feature = "postgres")))]
compile_error!("enable at least one storage feature: `sqlite` or `postgres`");

pub use shared::error::{AppError, internal_error};
pub use shared::{error, learning, pagination, server};
#[cfg(feature = "sqlite")]
pub(crate) use v1::api_docs;

// Preserve the existing crate API while the SQLite implementation lives under
// `v1`; integration tests and downstream callers do not need path changes.
#[cfg(feature = "sqlite")]
pub use v1::{
    categories, config, customers, db, inventory, named_entities, orders,
    products, seeder, warehouses,
};
#[cfg(feature = "sqlite")]
pub(crate) use v1::{common, db_error};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, rejection::JsonRejection},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

/// Maximum accepted HTTP request body size (5 MiB).
pub const MAX_BODY_BYTES: usize = 5 * 1024 * 1024;

/// JSON payload returned by the liveness endpoint.
#[derive(Debug, Serialize, ToSchema)]
pub struct HealthResponse {
    /// Current service status; `ok` means the process is responding.
    pub status: String,
}

/// Add the shared request-body size limit to an Axum router.
pub fn apply_body_limit(router: Router) -> Router {
    router.layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
}

// Preserve the original public entry points while the SQLite composition root
// is owned by the v1 implementation.
#[cfg(feature = "sqlite")]
pub use v1::app::{AppState, app, app_with_cors_origin};

#[utoipa::path(
    get,
    path = "/health",
    operation_id = "healthCheck",
    responses((status = 200, description = "Service is healthy", body = HealthResponse))
)]
pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok".to_owned() })
}

/// Lightweight liveness probe for polling clients.
pub(crate) async fn ping() -> axum::http::StatusCode {
    axum::http::StatusCode::NO_CONTENT
}

/// Convert Axum's JSON extractor rejection into the standard API response.
pub fn json_rejection_response(rejection: JsonRejection) -> Response {
    AppError::from(rejection).into_response()
}

pub mod runtime;
