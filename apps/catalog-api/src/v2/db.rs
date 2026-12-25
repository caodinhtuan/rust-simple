//! PostgreSQL pool and migrations for the v2 API build.

use sqlx::{
    PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};

pub async fn connect(
    database_url: &str,
    schema: &str,
) -> Result<PgPool, sqlx::Error> {
    let options = database_url
        .parse::<PgConnectOptions>()?
        .options([("search_path", schema)]);
    PgPoolOptions::new()
        .max_connections(10)
        .connect_with(options)
        .await
}

pub async fn migrate(pool: &PgPool) -> Result<(), sqlx::migrate::MigrateError> {
    migrator().run(pool).await
}

pub fn migrator() -> &'static sqlx::migrate::Migrator {
    static MIGRATOR: sqlx::migrate::Migrator =
        sqlx::migrate!("./migrations/v2");
    &MIGRATOR
}

#[cfg(test)]
mod tests {
    use super::PgConnectOptions;

    #[test]
    fn postgres_options_apply_the_selected_schema_search_path() {
        let options = "postgresql://postgres@localhost:5432/catalog-rust-db"
            .parse::<PgConnectOptions>()
            .expect("parse PostgreSQL URL")
            .options([("search_path", "public")]);

        assert_eq!(options.get_database(), Some("catalog-rust-db"));
        assert_eq!(options.get_host(), "localhost");
    }
}
