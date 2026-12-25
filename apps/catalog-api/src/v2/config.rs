//! Runtime configuration for the PostgreSQL API build.

use axum::http::HeaderValue;
use std::net::SocketAddr;

#[derive(Clone)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub database_url: String,
    pub database_schema: String,
    pub cors_allowed_origin: Vec<HeaderValue>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("missing required environment variable: {0}")]
    MissingVariable(&'static str),
    #[error("invalid BIND_ADDR")]
    BindAddress,
    #[error("invalid DATABASE_URL: expected postgres:// or postgresql:// URL")]
    DatabaseUrl,
    #[error(
        "invalid CORS_ALLOWED_ORIGIN: expected comma-separated http(s) origins"
    )]
    CorsOrigin,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let values = crate::shared::config::Environment::load_for("v2")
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
        cors_origin: &str,
    ) -> Result<Self, ConfigError> {
        let bind_addr =
            bind_addr.parse().map_err(|_| ConfigError::BindAddress)?;
        let mut parsed_database_url = url::Url::parse(database_url)
            .map_err(|_| ConfigError::DatabaseUrl)?;
        if !matches!(parsed_database_url.scheme(), "postgres" | "postgresql")
            || parsed_database_url.host_str().is_none()
        {
            return Err(ConfigError::DatabaseUrl);
        }
        let schemas = parsed_database_url
            .query_pairs()
            .filter(|(key, _)| key == "schema")
            .map(|(_, value)| value.into_owned())
            .collect::<Vec<_>>();
        if schemas.len() > 1 {
            return Err(ConfigError::DatabaseUrl);
        }
        let database_schema = schemas
            .first()
            .cloned()
            .unwrap_or_else(|| "public".to_owned());
        if !valid_schema_name(&database_schema) {
            return Err(ConfigError::DatabaseUrl);
        }
        if !schemas.is_empty() {
            let retained_query = parsed_database_url
                .query_pairs()
                .filter(|(key, _)| key != "schema")
                .map(|(key, value)| (key.into_owned(), value.into_owned()))
                .collect::<Vec<_>>();
            parsed_database_url.set_query(None);
            if !retained_query.is_empty() {
                parsed_database_url
                    .query_pairs_mut()
                    .extend_pairs(retained_query);
            }
        }

        let cors_allowed_origin =
            crate::shared::cors::parse_origins(cors_origin)
                .ok_or(ConfigError::CorsOrigin)?;

        Ok(Self {
            bind_addr,
            database_url: parsed_database_url.to_string(),
            database_schema,
            cors_allowed_origin,
        })
    }
}

fn valid_schema_name(schema: &str) -> bool {
    if schema.len() > 63 {
        return false;
    }
    let mut characters = schema.chars();
    characters.next().is_some_and(|character| {
        character == '_' || character.is_ascii_lowercase()
    }) && characters.all(|character| {
        character == '_'
            || character.is_ascii_lowercase()
            || character.is_ascii_digit()
    })
}

#[cfg(test)]
mod tests {
    use super::{Config, ConfigError};

    #[test]
    fn accepts_postgres_urls_and_valid_origin() {
        let config = Config::from_values(
            "127.0.0.1:3000",
            "postgresql://postgres@localhost:5432/catalog-rust-db?schema=public",
            "http://127.0.0.1:8080",
        )
        .expect("valid PostgreSQL configuration");

        assert_eq!(config.database_schema, "public");
        assert_eq!(
            config.database_url,
            "postgresql://postgres@localhost:5432/catalog-rust-db"
        );
    }

    #[test]
    fn rejects_sqlite_urls_for_the_v2_build() {
        assert!(matches!(
            Config::from_values(
                "127.0.0.1:3000",
                "sqlite://data/catalog.db",
                "http://127.0.0.1:8080",
            ),
            Err(ConfigError::DatabaseUrl)
        ));
    }

    #[test]
    fn rejects_unsafe_postgres_schema_names() {
        assert!(matches!(
            Config::from_values(
                "127.0.0.1:3000",
                "postgresql://postgres@localhost/catalog?schema=public%3Bdrop%20schema%20public",
                "http://127.0.0.1:8080",
            ),
            Err(ConfigError::DatabaseUrl)
        ));
        assert!(matches!(
            Config::from_values(
                "127.0.0.1:3000",
                "postgresql://postgres@localhost/catalog?schema=MixedCase",
                "http://127.0.0.1:8080",
            ),
            Err(ConfigError::DatabaseUrl)
        ));
    }
}
