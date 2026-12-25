//! Environment loading shared by database-specific configuration parsers.

pub struct Environment {
    pub bind_addr: String,
    pub database_url: String,
    pub cors_origin: String,
}

impl Environment {
    pub fn load_for(version: &str) -> Result<Self, &'static str> {
        let env_path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".env");
        let _ = dotenvy::from_path(env_path);
        Self::from_lookup(version, |key| std::env::var(key))
    }

    fn from_lookup(
        version: &str,
        get: impl Fn(&str) -> Result<String, std::env::VarError>,
    ) -> Result<Self, &'static str> {
        let required = |name| get(name).map_err(|_| name);
        Ok(Self {
            bind_addr: required("BIND_ADDR")?,
            database_url: {
                let key = if version == "v1" {
                    "DATABASE_URL_V1"
                } else {
                    "DATABASE_URL_V2"
                };
                get(key).or_else(|_| get("DATABASE_URL")).map_err(|_| key)?
            },
            cors_origin: required("CORS_ALLOWED_ORIGIN")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Environment;
    use std::collections::HashMap;

    #[test]
    fn loads_version_specific_values_and_falls_back_to_database_url() {
        let values = HashMap::from([
            ("BIND_ADDR", "127.0.0.1:3000"),
            ("DATABASE_URL_V1", "sqlite:///tmp/v1.db"),
            ("DATABASE_URL_V2", "postgresql://localhost/v2"),
            ("DATABASE_URL", "sqlite:///tmp/fallback.db"),
            ("CORS_ALLOWED_ORIGIN", "http://localhost:8080"),
        ]);
        let lookup = |key: &str| {
            values
                .get(key)
                .map(|value| (*value).to_owned())
                .ok_or(std::env::VarError::NotPresent)
        };

        let v1 = Environment::from_lookup("v1", lookup)
            .expect("v1 values are present");
        assert_eq!(v1.database_url, "sqlite:///tmp/v1.db");
        let v2 = Environment::from_lookup("v2", lookup)
            .expect("v2 values are present");
        assert_eq!(v2.database_url, "postgresql://localhost/v2");

        let fallback = Environment::from_lookup("v2", |key| {
            if key == "DATABASE_URL_V2" {
                Err(std::env::VarError::NotPresent)
            } else {
                values
                    .get(key)
                    .map(|value| (*value).to_owned())
                    .ok_or(std::env::VarError::NotPresent)
            }
        })
        .expect("generic database URL is a fallback");
        assert_eq!(fallback.database_url, "sqlite:///tmp/fallback.db");

        assert_eq!(
            Environment::from_lookup("v1", |_| {
                Err(std::env::VarError::NotPresent)
            })
            .err(),
            Some("BIND_ADDR")
        );
    }
}
