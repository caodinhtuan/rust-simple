//! Operations always select exactly one database before connecting.
use catalog_api::runtime::registry::{BackendKind, Descriptor};
#[path = "operation_args.rs"]
mod operation_args;
macro_rules! reset_operation {
    ($name:ident, $backend:ident, $sqlite:meta, $postgres:meta) => {
        async fn $name(target: Descriptor, execute: bool) -> Result<(), Box<dyn std::error::Error>> {
            use catalog_api::$backend::{config::Config, reset};
            let url = operation_args::url(target)?;
            let config = Config::from_values(
                &std::env::var("BIND_ADDR")?,
                &url,
                &std::env::var("CORS_ALLOWED_ORIGIN")?,
            )?;
            #[cfg($sqlite)]
            let pool = {
                if !config.database_path.is_file() {
                    return Err(
                        "SQLite database does not exist; reset will not create or migrate it"
                            .into(),
                    );
                }
                println!("SQLite target: {}", config.database_path.display());
                sqlx::sqlite::SqlitePoolOptions::new()
                    .max_connections(1)
                    .connect_with(
                        sqlx::sqlite::SqliteConnectOptions::new()
                            .filename(&config.database_path)
                            .create_if_missing(false)
                            .foreign_keys(true)
                            .read_only(!execute)
                            .busy_timeout(std::time::Duration::from_secs(5)),
                    )
                    .await?
            };
            #[cfg($postgres)]
            let pool = {
                let url = url::Url::parse(&config.database_url)?;
                println!(
                    "PostgreSQL target: {}:{}/{} (schema: {})",
                    url.host_str().unwrap_or_default(),
                    url.port().unwrap_or(5432),
                    url.path().trim_start_matches('/'),
                    config.database_schema
                );
                catalog_api::$backend::db::connect(&config.database_url, &config.database_schema)
                    .await?
            };
            let result: Result<(), sqlx::Error> = async {
                for (table, count) in reset::counts(&pool).await? {
                    println!("{table}: {count}");
                }
                if execute {
                    reset::reset_data(&pool).await?;
                    println!("Reset committed. Schema/migrations retained.");
                } else {
                    println!("Preview only: no rows changed. Run with --yes to reset this target.");
                }
                Ok(())
            }
            .await;
            pool.close().await;
            result?;
            Ok(())
        }
    };
}
#[cfg(feature = "sqlite")]
reset_operation!(run_sqlite, v1, all(), any());
#[cfg(feature = "postgres")]
reset_operation!(run_postgres, v2, any(), all());

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(args) = operation_args::parse(true)? else {
        return Ok(());
    };
    match args.target.backend {
        #[cfg(feature = "sqlite")]
        BackendKind::Sqlite => run_sqlite(args.target, args.execute).await,
        #[cfg(feature = "postgres")]
        BackendKind::Postgres => run_postgres(args.target, args.execute).await,
    }
}
