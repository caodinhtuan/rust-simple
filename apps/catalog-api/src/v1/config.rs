//! Runtime settings are parsed into owned types before startup touches the DB/network.

use axum::http::HeaderValue;
use std::{net::SocketAddr, path::PathBuf};

#[derive(Debug, Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub database_path: PathBuf,
    pub cors_allowed_origin: Vec<HeaderValue>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("missing required environment variable: {0}")]
    MissingVariable(&'static str),
    #[error("invalid BIND_ADDR: {0}")]
    BindAddress(String),
    #[error(
        "invalid DATABASE_URL: expected a local sqlite:// file URL without query options"
    )]
    DatabaseUrl,
    #[error(
        "invalid CORS_ALLOWED_ORIGIN: expected comma-separated http(s) origins"
    )]
    CorsOrigin,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let values = crate::shared::config::Environment::load_for("v1")
            .map_err(ConfigError::MissingVariable)?;
        Self::from_values(
            &values.bind_addr,
            &values.database_url,
            &values.cors_origin,
        )
    }

    pub fn from_values(
        bind_addr: &str,
        database_url: &str,
        cors_allowed_origin: &str,
    ) -> Result<Self, ConfigError> {
        let bind_addr =
            bind_addr
                .parse()
                .map_err(|error: std::net::AddrParseError| {
                    ConfigError::BindAddress(error.to_string())
                })?;
        let path = database_url
            .strip_prefix("sqlite://")
            .filter(|path| {
                !path.is_empty()
                    && *path != ":memory:"
                    && !path.contains('?')
                    && !path.contains('#')
            })
            .ok_or(ConfigError::DatabaseUrl)?;
        let path = PathBuf::from(path);
        let database_path =
            if path.is_absolute() { path } else { workspace_root().join(path) };

        let cors_allowed_origin =
            crate::shared::cors::parse_origins(cors_allowed_origin)
                .ok_or(ConfigError::CorsOrigin)?;

        Ok(Self { bind_addr, database_path, cors_allowed_origin })
    }
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .map_or_else(|| PathBuf::from("."), std::path::Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::Config;
    use std::path::Path;

    #[test]
    fn relative_database_urls_resolve_from_the_workspace_root() {
        let config = Config::from_values(
            "127.0.0.1:3000",
            "sqlite://data/catalog.db",
            "http://127.0.0.1:8080",
        )
        .expect("valid development config");
        let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("catalog-api is nested in the workspace");

        assert_eq!(
            config.database_path,
            workspace_root.join("data/catalog.db")
        );
    }

    #[test]
    fn absolute_database_urls_keep_their_explicit_path() {
        let config = Config::from_values(
            "127.0.0.1:3000",
            "sqlite:///tmp/catalog-test.db",
            "http://127.0.0.1:8080",
        )
        .expect("valid absolute database path");

        assert_eq!(config.database_path, Path::new("/tmp/catalog-test.db"));
    }
}
