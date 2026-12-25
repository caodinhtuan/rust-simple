//! Integration tests for schema migrations, upgrades, and sample data.

mod common;

#[path = "database/migrations.rs"]
mod migrations;
#[path = "database/schema_upgrade.rs"]
mod schema_upgrade;
#[path = "database/seeding.rs"]
mod seeding;
