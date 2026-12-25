use std::time::Duration;

use super::{database_url, registry::BackendKind};

#[derive(Clone, Default)]
pub(super) struct Backends {
    #[cfg(feature = "sqlite")]
    pub(super) sqlite: Option<sqlx::SqlitePool>,
    #[cfg(feature = "postgres")]
    pub(super) postgres: Option<sqlx::PgPool>,
}

impl Backends {
    pub async fn close(&self) {
        #[cfg(feature = "sqlite")]
        if let Some(pool) = &self.sqlite {
            pool.close().await;
        }
        #[cfg(feature = "postgres")]
        if let Some(pool) = &self.postgres {
            pool.close().await;
        }
    }

    pub(super) async fn initialize(
        &mut self,
        backend: BackendKind,
        bind: &str,
        cors: &str,
        count: usize,
    ) -> Result<(), Box<dyn std::error::Error>> {
        match backend {
            #[cfg(feature = "sqlite")]
            BackendKind::Sqlite => {
                let url =
                    database_url(backend.database_config_version(), count)?;
                let config =
                    crate::v1::config::Config::from_values(bind, &url, cors)?;
                if let Some(parent) = config.database_path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }
                let pool = connect_for_version(
                    backend,
                    crate::v1::db::connect(&config.database_path),
                )
                .await?;
                if let Some(pool) = pool {
                    self.sqlite = Some(pool.clone());
                    crate::v1::db::migrate(&pool).await?;
                }
            }
            #[cfg(feature = "postgres")]
            BackendKind::Postgres => {
                let url =
                    database_url(backend.database_config_version(), count)?;
                let mut config =
                    crate::v2::config::Config::from_values(bind, &url, cors)?;
                if let Ok(schema) = std::env::var("DATABASE_SCHEMA_V2") {
                    if schema.is_empty()
                        || schema.len() > 63
                        || !schema.bytes().enumerate().all(|(i, c)| {
                            c == b'_'
                                || c.is_ascii_lowercase()
                                || (i > 0 && c.is_ascii_digit())
                        })
                    {
                        return Err("invalid DATABASE_SCHEMA_V2".into());
                    }
                    config.database_schema = schema;
                }
                let pool = connect_for_version(
                    backend,
                    crate::v2::db::connect(
                        &config.database_url,
                        &config.database_schema,
                    ),
                )
                .await?;
                if let Some(pool) = pool {
                    self.postgres = Some(pool.clone());
                    crate::v2::db::migrate(&pool).await?;
                }
            }
        }
        Ok(())
    }

    pub(super) async fn is_ready(&self, backend: BackendKind) -> bool {
        tokio::time::timeout(Duration::from_secs(1), async {
            match backend {
                #[cfg(feature = "sqlite")]
                BackendKind::Sqlite => {
                    let Some(pool) = &self.sqlite else { return false };
                    sqlx::query("SELECT 1").execute(pool).await.is_ok()
                }
                #[cfg(feature = "postgres")]
                BackendKind::Postgres => {
                    let Some(pool) = &self.postgres else { return false };
                    sqlx::query("SELECT 1").execute(pool).await.is_ok()
                }
            }
        })
        .await
        .unwrap_or(false)
    }
}

async fn connect_for_version<Pool>(
    backend: BackendKind,
    connect: impl Future<Output = Result<Pool, sqlx::Error>>,
) -> Result<Option<Pool>, sqlx::Error> {
    match tokio::time::timeout(Duration::from_secs(5), connect).await {
        Ok(Ok(pool)) => Ok(Some(pool)),
        Ok(Err(error @ (sqlx::Error::Io(_) | sqlx::Error::PoolTimedOut))) => {
            tracing::warn!(?backend, %error, "backend unavailable during startup");
            Ok(None)
        }
        Ok(Err(error)) => Err(error),
        Err(_) => {
            tracing::warn!(
                ?backend,
                "backend connection timed out during startup"
            );
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOME_BACKEND: BackendKind =
        super::super::registry::COMPILED[0].backend;

    async fn connect(
        result: Result<(), sqlx::Error>,
    ) -> Result<Option<()>, sqlx::Error> {
        connect_for_version(SOME_BACKEND, async { result }).await
    }

    #[tokio::test]
    async fn unavailable_backends_are_skipped_but_other_errors_fail_startup() {
        assert_eq!(connect(Ok(())).await.unwrap(), Some(()));
        let refused =
            std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        assert_eq!(connect(Err(sqlx::Error::Io(refused))).await.unwrap(), None);
        assert_eq!(
            connect(Err(sqlx::Error::PoolTimedOut)).await.unwrap(),
            None
        );
        assert!(connect(Err(sqlx::Error::RowNotFound)).await.is_err());
    }

    #[tokio::test]
    async fn a_backend_that_never_answers_is_skipped_after_the_timeout() {
        let pending = std::future::pending::<Result<(), sqlx::Error>>();
        let pool = connect_for_version(SOME_BACKEND, pending).await;
        assert_eq!(pool.unwrap(), None);
    }

    #[tokio::test]
    async fn backends_without_a_pool_are_never_ready() {
        let backends = Backends::default();
        for descriptor in super::super::registry::COMPILED {
            assert!(!backends.is_ready(descriptor.backend).await);
        }
        backends.close().await;
    }
}
