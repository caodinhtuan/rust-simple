use catalog_api::config::Config;
use std::path::Path;

fn workspace_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("catalog-api is nested in the workspace")
}

#[test]
fn config_parses_example_values() {
    let config = Config::from_values(
        "127.0.0.1:3000",
        "sqlite://data/catalog.db",
        "http://127.0.0.1:8080",
    )
    .expect("example config");
    assert_eq!(config.bind_addr.to_string(), "127.0.0.1:3000");
    assert_eq!(
        config.database_path,
        workspace_root().join("data/catalog.db")
    );
    assert_eq!(config.cors_allowed_origin[0], "http://127.0.0.1:8080");
}

#[test]
fn config_parses_explicit_values() {
    let config = Config::from_values(
        "127.0.0.1:4312",
        "sqlite://tmp/catalog.db",
        "https://catalog.example.test",
    )
    .expect("valid config");
    assert_eq!(config.bind_addr.to_string(), "127.0.0.1:4312");
    assert_eq!(
        config.database_path,
        workspace_root().join("tmp/catalog.db")
    );
    assert_eq!(
        config.cors_allowed_origin[0],
        "https://catalog.example.test"
    );
}

#[test]
fn config_rejects_invalid_address_and_database_url_with_context() {
    let address_error = Config::from_values(
        "not-an-address",
        "sqlite://data/catalog.db",
        "http://127.0.0.1:8080",
    )
    .expect_err("invalid address should fail");
    assert!(address_error.to_string().contains("BIND_ADDR"));

    for database_url in [
        "postgres://localhost/catalog",
        "sqlite://",
        "sqlite://file.db?mode=ro",
        "sqlite://:memory:",
    ] {
        let error = Config::from_values(
            "127.0.0.1:3000",
            database_url,
            "http://127.0.0.1:8080",
        )
        .expect_err("unsupported database URL should fail");
        assert!(error.to_string().contains("DATABASE_URL"));
    }

    assert!(
        Config::from_values(
            "127.0.0.1:3000",
            "sqlite://data/catalog.db",
            "not an origin"
        )
        .is_err()
    );
}
