//! SQLite v1 application state and router composition.

use crate::config::{Config, ConfigError};
use axum::Router;

/// Shared SQLite pool injected into v1 handlers.
#[derive(Clone)]
pub struct AppState {
    pub pool: sqlx::SqlitePool,
    pub category_repository: std::sync::Arc<
        dyn crate::shared::ports::categories::CategoryRepository,
    >,
}

/// Build the v1 router from environment configuration and a database pool.
pub fn app(pool: sqlx::SqlitePool) -> Result<Router, ConfigError> {
    let config = Config::from_env()?;
    Ok(app_with_cors_origin(pool, config.cors_allowed_origin))
}

/// Build the v1 router with an explicitly allowed browser origin.
pub fn app_with_cors_origin(
    pool: sqlx::SqlitePool,
    allowed_origin: impl Into<tower_http::cors::AllowOrigin>,
) -> Router {
    crate::v1::routes::build(pool, allowed_origin)
}
