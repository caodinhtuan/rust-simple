use super::{Backends, Version};
use axum::{Router, http::HeaderValue};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum BackendKind {
    #[cfg(feature = "sqlite")]
    Sqlite,
    #[cfg(feature = "postgres")]
    Postgres,
}

impl BackendKind {
    /// Legacy database configuration keys belong to the backend, even when
    /// multiple HTTP contracts share that backend.
    pub const fn database_config_version(self) -> &'static str {
        match self {
            #[cfg(feature = "sqlite")]
            Self::Sqlite => "v1",
            #[cfg(feature = "postgres")]
            Self::Postgres => "v2",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Descriptor {
    pub metadata: Version,
    pub backend: BackendKind,
    pub(super) router: fn(&Backends, Vec<HeaderValue>) -> Option<Router>,
}

#[cfg(feature = "sqlite")]
const V1: Descriptor = Descriptor {
    metadata: Version { version: "v1", engine: "SQLite", prefix: "/api/v1" },
    backend: BackendKind::Sqlite,
    router: |pools, origins| {
        pools
            .sqlite
            .clone()
            .map(|pool| crate::v1::routes::version_router(pool, origins))
    },
};
#[cfg(feature = "postgres")]
const V2: Descriptor = Descriptor {
    metadata: Version {
        version: "v2",
        engine: "PostgreSQL",
        prefix: "/api/v2",
    },
    backend: BackendKind::Postgres,
    router: |pools, origins| {
        pools
            .postgres
            .clone()
            .map(|pool| crate::v2::app::version_router(pool, origins))
    },
};

pub const COMPILED: &[Descriptor] = &[
    #[cfg(feature = "sqlite")]
    V1,
    #[cfg(feature = "postgres")]
    V2,
];

pub fn all_metadata() -> Vec<Version> {
    COMPILED
        .iter()
        .map(|descriptor| descriptor.metadata)
        .collect()
}

pub fn find(version: &str) -> Option<Descriptor> {
    COMPILED
        .iter()
        .copied()
        .find(|descriptor| descriptor.metadata.version == version)
}

pub(super) fn select(
    descriptors: &[Descriptor],
    versions: &BTreeSet<String>,
) -> Vec<Descriptor> {
    descriptors
        .iter()
        .copied()
        .filter(|descriptor| versions.contains(descriptor.metadata.version))
        .collect()
}

pub(super) fn required_backends(
    descriptors: &[Descriptor],
) -> BTreeSet<BackendKind> {
    descriptors
        .iter()
        .map(|descriptor| descriptor.backend)
        .collect()
}

fn validate(descriptors: &[Descriptor]) -> Result<(), String> {
    let mut versions = BTreeSet::new();
    let mut prefixes = BTreeSet::new();
    for descriptor in descriptors {
        let metadata = descriptor.metadata;
        if !versions.insert(metadata.version) {
            return Err(format!("duplicate API version {}", metadata.version));
        }
        if !prefixes.insert(metadata.prefix) {
            return Err(format!("duplicate API prefix {}", metadata.prefix));
        }
    }
    Ok(())
}

pub fn enabled(value: &str) -> Result<BTreeSet<String>, String> {
    validate(COMPILED)?;
    let mut versions = BTreeSet::new();
    for version in value.split(',').map(str::trim) {
        if version.is_empty() {
            return Err("API_ENABLED_VERSIONS contains an empty version".into());
        }
        if find(version).is_none() {
            return Err(format!(
                "{version:?} is not available in this binary for API_ENABLED_VERSIONS"
            ));
        }
        if !versions.insert(version.to_owned()) {
            return Err(format!(
                "duplicate API version {version} in API_ENABLED_VERSIONS"
            ));
        }
    }
    Ok(versions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptors_share_backend_setup_but_need_unique_contracts() {
        let first = COMPILED[0];
        let mut second = first;
        second.metadata.version = "v9";
        assert!(validate(&[first, second]).unwrap_err().contains("prefix"));
        second.metadata.prefix = "/api/v9";
        assert!(validate(&[first, second]).is_ok());
        assert_eq!(required_backends(&[first, second]).len(), 1);
        assert!(validate(&[first, first]).unwrap_err().contains("version"));
        let selected = select(&[first, second], &BTreeSet::from(["v9".into()]));
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].metadata.version, "v9");
    }

    #[cfg(feature = "sqlite")]
    #[tokio::test]
    async fn two_contracts_see_one_migrated_pool_and_close_together() {
        use axum::{body::Body, http::Request, routing::get};
        use tower::ServiceExt;

        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        crate::v1::db::migrate(&pool).await.unwrap();
        let backends = Backends {
            sqlite: Some(pool.clone()),
            #[cfg(feature = "postgres")]
            postgres: None,
        };
        let next = Descriptor {
            metadata: Version {
                version: "v3",
                prefix: "/api/v3",
                ..V1.metadata
            },
            router: |pools, _| {
                let pool = pools.sqlite.clone()?;
                Some(Router::new().route(
                    "/api/v3/categories",
                    get(move || async move {
                        sqlx::query("SELECT id FROM categories LIMIT 1")
                            .fetch_all(&pool)
                            .await
                            .map(|_| axum::http::StatusCode::OK)
                            .unwrap_or(
                                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                            )
                    }),
                ))
            },
            ..V1
        };
        let descriptors = [V1, next];
        assert_eq!(required_backends(&descriptors).len(), 1);
        let origins = vec![HeaderValue::from_static("http://127.0.0.1:8080")];
        let router = descriptors.into_iter().fold(
            Router::new(),
            |router, descriptor| {
                router.merge(
                    (descriptor.router)(&backends, origins.clone()).unwrap(),
                )
            },
        );
        for path in ["/api/v1/categories", "/api/v3/categories"] {
            let response = router
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(response.status(), axum::http::StatusCode::OK);
        }
        backends.close().await;
        assert!(pool.is_closed());
    }

    #[test]
    fn rejects_duplicate_enabled_versions() {
        let version = COMPILED[0].metadata.version;
        assert!(enabled(&format!("{version},{version}")).is_err());
    }

    #[test]
    fn registry_metadata_and_enabled_versions_are_consistent() {
        assert_eq!(all_metadata().len(), COMPILED.len());
        for descriptor in COMPILED {
            assert_eq!(
                find(descriptor.metadata.version).unwrap().backend,
                descriptor.backend
            );
        }
        for invalid in ["", "v1,", ",v1", "v1,,v2", "v99"] {
            assert!(enabled(invalid).is_err(), "{invalid:?}");
        }
        if cfg!(all(feature = "sqlite", feature = "postgres")) {
            assert_eq!(enabled("v2, v1").unwrap().len(), 2);
        }
    }
}
