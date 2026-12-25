//! Embed the frontend API origin and configured version into the compiled WASM binary.

use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(
        std::env::var_os("CARGO_MANIFEST_DIR")
            .expect("Cargo sets CARGO_MANIFEST_DIR"),
    );
    let dotenv_path = manifest_dir.join(".env");
    println!("cargo:rerun-if-changed={}", dotenv_path.display());
    println!("cargo:rerun-if-env-changed=CATALOG_API_URL");
    println!("cargo:rerun-if-env-changed=CATALOG_API_VERSION");

    let api_version_override = std::env::var("CATALOG_API_VERSION").ok();
    if dotenv_path.exists() {
        dotenvy::from_path(&dotenv_path).unwrap_or_else(|error| {
            panic!("failed to load {}: {error}", dotenv_path.display())
        });
    }
    // Environment variables take precedence over the local development default.
    let api_base_url = std::env::var("CATALOG_API_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:3000".to_owned());

    println!("cargo:rustc-env=CATALOG_API_URL={api_base_url}");
    for key in [
        "CATALOG_INVOICE_SELLER_NAME",
        "CATALOG_INVOICE_SELLER_LOGO",
        "CATALOG_INVOICE_SELLER_ADDRESS",
        "CATALOG_INVOICE_SELLER_CONTACT",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
        if let Ok(value) = std::env::var(key) {
            assert!(
                !value.contains(['\n', '\r']),
                "{key} must be a single line"
            );
            let value = value.trim();
            if key == "CATALOG_INVOICE_SELLER_LOGO" && !value.is_empty() {
                assert!(
                    value.starts_with('/')
                        && !value.starts_with("//")
                        && !value.contains('\\'),
                    "{key} must be a path on the frontend origin"
                );
            }
            println!("cargo:rustc-env={key}={value}");
        }
    }

    let api_version = api_version_override
        .or_else(|| std::env::var("CATALOG_API_VERSION").ok())
        .unwrap_or_else(|| "v1".to_owned());
    let api_version = api_version.trim();
    let digits = api_version.strip_prefix('v').unwrap_or_default();
    assert!(
        !digits.starts_with('0')
            && digits.bytes().all(|byte| byte.is_ascii_digit())
            && digits.parse::<u32>().is_ok(),
        "CATALOG_API_VERSION must be v followed by a positive version number"
    );
    println!("cargo:rustc-env=CATALOG_API_VERSION={api_version}");
}
