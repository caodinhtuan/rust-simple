//! One-way import from a read-only v1 SQLite snapshot into an empty v2 target.

use catalog_import::importer;
use std::{env, path::PathBuf};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let env_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../apps/catalog-api/.env");
    let _ = dotenvy::from_path(env_path);
    let snapshot = parse_snapshot_path()?;
    let target_url = env::var("CATALOG_V2_IMPORT_DATABASE_URL")
        .or_else(|_| env::var("DATABASE_URL"))
        .map_err(
            |_| "set CATALOG_V2_IMPORT_DATABASE_URL or DATABASE_URL in apps/catalog-api/.env",
        )?;

    let result = importer::import_snapshot(&snapshot, &target_url).await?;
    println!(
        "Imported SQLite snapshot into PostgreSQL: {} rows across {} tables (including optional demo-seed metadata); foreign keys and inventory/order totals validated.",
        result.total_rows,
        importer::TABLES.len()
    );
    Ok(())
}

fn parse_snapshot_path() -> Result<PathBuf, Box<dyn std::error::Error>> {
    let mut arguments = env::args_os().skip(1);
    match (arguments.next(), arguments.next(), arguments.next()) {
        (Some(flag), Some(path), None) if flag == "--sqlite-snapshot" => Ok(PathBuf::from(path)),
        _ => Err(
            "usage: cargo run -p catalog-import -- --sqlite-snapshot <read-only-v1-db-path>".into(),
        ),
    }
}
