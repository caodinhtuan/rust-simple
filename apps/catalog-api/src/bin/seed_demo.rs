//! Operations always select exactly one database before connecting.
use catalog_api::runtime::registry::{BackendKind, Descriptor};
#[path = "operation_args.rs"]
mod operation_args;
macro_rules! seed_operation {
    ($name:ident, $backend:ident, $sqlite:meta, $postgres:meta) => {
        async fn $name(target: Descriptor) -> Result<(), Box<dyn std::error::Error>> {
            use catalog_api::$backend::{config::Config, db, seeder};
            let url = operation_args::url(target)?;
            let config = Config::from_values(
                &std::env::var("BIND_ADDR")?,
                &url,
                &std::env::var("CORS_ALLOWED_ORIGIN")?,
            )?;
            #[cfg($sqlite)]
            let pool = {
                if let Some(parent) = config.database_path.parent() {
                    tokio::fs::create_dir_all(parent).await?;
                }
                db::connect(&config.database_path).await?
            };
            #[cfg($postgres)]
            let pool = db::connect(&config.database_url, &config.database_schema).await?;
            db::migrate(&pool).await?;
            let result = seeder::seed_demo_data(&pool).await;
            pool.close().await;
            let summary = result?;
            println!(
                "{} seed complete: category={}, product={}, customer={}, warehouse={}, order={}",
                target.metadata.version,
                summary.category_id,
                summary.product_id,
                summary.customer_id,
                summary.warehouse_id,
                summary.order_id
            );
            Ok(())
        }
    };
}
#[cfg(feature = "sqlite")]
seed_operation!(run_sqlite, v1, all(), any());
#[cfg(feature = "postgres")]
seed_operation!(run_postgres, v2, any(), all());

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(args) = operation_args::parse(false)? else {
        return Ok(());
    };
    match args.target.backend {
        #[cfg(feature = "sqlite")]
        BackendKind::Sqlite => run_sqlite(args.target).await,
        #[cfg(feature = "postgres")]
        BackendKind::Postgres => run_postgres(args.target).await,
    }
}
