use catalog_api::runtime::registry::{COMPILED, Descriptor};

pub struct Arguments {
    pub target: Descriptor,
    #[allow(dead_code)]
    pub execute: bool,
}
pub fn parse(
    reset: bool,
) -> Result<Option<Arguments>, Box<dyn std::error::Error>> {
    let _ = dotenvy::from_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".env"),
    );
    parse_args(std::env::args().skip(1), reset, COMPILED)
}

fn parse_args(
    args: impl Iterator<Item = String>,
    reset: bool,
    targets: &[Descriptor],
) -> Result<Option<Arguments>, Box<dyn std::error::Error>> {
    let available = || {
        targets
            .iter()
            .map(|target| target.metadata.version)
            .collect::<Vec<_>>()
            .join("|")
    };
    let mut args = args;
    let mut version = None;
    let mut execute = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!(
                    "--version {} selects one database. Reset previews counts; --yes executes deletion.",
                    available()
                );
                return Ok(None);
            }
            "--version" if version.is_none() => {
                version = Some(args.next().ok_or_else(|| {
                    format!("--version requires {}", available())
                })?);
            }
            "--yes" if reset && !execute => execute = true,
            _ => return Err("unknown or duplicate argument".into()),
        }
    }
    let target = match version {
        Some(version) => targets
            .iter()
            .copied()
            .find(|target| target.metadata.version == version)
            .ok_or_else(|| {
                format!(
                    "--version requires one compiled version ({})",
                    available()
                )
            })?,
        None => match targets {
            [target] => *target,
            _ => {
                return Err(format!("specify --version {}", available()).into());
            }
        },
    };
    Ok(Some(Arguments { target, execute }))
}

pub fn url(target: Descriptor) -> Result<String, Box<dyn std::error::Error>> {
    let url = catalog_api::runtime::database_url(
        target.backend.database_config_version(),
        COMPILED.len(),
    )?;
    match target.backend {
        #[cfg(feature = "sqlite")]
        catalog_api::runtime::registry::BackendKind::Sqlite => Ok(url),
        #[cfg(feature = "postgres")]
        catalog_api::runtime::registry::BackendKind::Postgres => {
            match std::env::var("DATABASE_SCHEMA_V2") {
                Ok(schema) => Ok(with_schema(&url, &schema)?),
                Err(_) => Ok(url),
            }
        }
    }
}

#[cfg(any(feature = "postgres", test))]
fn with_schema(url: &str, schema: &str) -> Result<String, url::ParseError> {
    let mut parsed = url::Url::parse(url)?;
    let pairs: Vec<_> = parsed
        .query_pairs()
        .filter(|(key, _)| key != "schema")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    parsed.set_query(None);
    parsed
        .query_pairs_mut()
        .extend_pairs(pairs)
        .append_pair("schema", schema);
    Ok(parsed.to_string())
}

#[cfg(test)]
mod tests {
    use super::{parse_args, url, with_schema};
    use catalog_api::runtime::registry::COMPILED;

    #[test]
    fn a_new_registered_version_uses_its_declared_backend() {
        let mut next = COMPILED[0];
        next.metadata.version = "v9";
        let targets = [COMPILED[0], next];
        let args = parse_args(args(&["--version", "v9"]), false, &targets)
            .unwrap()
            .unwrap();
        assert_eq!(args.target.metadata.version, "v9");
        assert_eq!(args.target.backend, COMPILED[0].backend);
    }

    fn args(values: &[&str]) -> impl Iterator<Item = String> {
        values
            .iter()
            .map(|value| (*value).to_owned())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn parses_help_versions_reset_flags_and_rejects_invalid_arguments() {
        assert!(
            parse_args(args(&["--help"]), false, COMPILED)
                .unwrap()
                .is_none()
        );
        assert!(parse_args(args(&["-h"]), true, COMPILED).unwrap().is_none());
        let target = COMPILED[0];
        let version = target.metadata.version;
        let selected =
            parse_args(args(&["--version", version]), false, COMPILED)
                .unwrap()
                .unwrap();
        assert_eq!(selected.target.metadata.version, version);
        assert!(!selected.execute);

        let reset =
            parse_args(args(&["--version", version, "--yes"]), true, COMPILED)
                .unwrap()
                .unwrap();
        assert_eq!(reset.target.metadata.version, version);
        assert!(reset.execute);
        assert!(parse_args(args(&[]), false, &[target]).is_ok());
        assert_eq!(
            parse_args(args(&[]), false, COMPILED).is_ok(),
            COMPILED.len() == 1
        );
        assert!(
            parse_args(
                args(&["--version", &format!("{version},{version}")]),
                false,
                COMPILED
            )
            .is_err()
        );
        for invalid in [
            vec!["--version"],
            vec!["--version", version, "--version", version],
            vec!["--version", "unknown"],
            vec!["--version", version, "--yes"],
            vec!["--unknown"],
        ] {
            assert!(parse_args(args(&invalid), false, COMPILED).is_err());
        }
        assert!(
            parse_args(
                args(&["--version", version, "--yes", "--yes"]),
                true,
                COMPILED
            )
            .is_err()
        );
    }

    #[test]
    fn replaces_schema_without_losing_other_query_parameters() {
        assert_eq!(
            with_schema(
                "postgresql://user@localhost/catalog?sslmode=disable&schema=old",
                "catalog_test",
            )
            .expect("valid URL"),
            "postgresql://user@localhost/catalog?sslmode=disable&schema=catalog_test"
        );
        assert!(with_schema("not a url", "catalog_test").is_err());

        let old_v1 = std::env::var_os("DATABASE_URL_V1");
        let old_v2 = std::env::var_os("DATABASE_URL_V2");
        let old_schema = std::env::var_os("DATABASE_SCHEMA_V2");
        unsafe {
            std::env::set_var("DATABASE_URL_V1", "sqlite:///tmp/args-v1.db");
            std::env::set_var(
                "DATABASE_URL_V2",
                "postgresql://user@localhost/catalog?sslmode=disable",
            );
            std::env::set_var("DATABASE_SCHEMA_V2", "args_test");
        }
        for target in COMPILED {
            let mut newer = *target;
            newer.metadata.version = "v99";
            let expected = match target.backend {
                #[cfg(feature = "sqlite")]
                catalog_api::runtime::registry::BackendKind::Sqlite => {
                    "sqlite:///tmp/args-v1.db"
                }
                #[cfg(feature = "postgres")]
                catalog_api::runtime::registry::BackendKind::Postgres => {
                    "postgresql://user@localhost/catalog?sslmode=disable&schema=args_test"
                }
            };
            assert_eq!(
                url(newer).expect("database URL from backend"),
                expected
            );
        }
        unsafe {
            match old_v1 {
                Some(value) => std::env::set_var("DATABASE_URL_V1", value),
                None => std::env::remove_var("DATABASE_URL_V1"),
            }
            match old_v2 {
                Some(value) => std::env::set_var("DATABASE_URL_V2", value),
                None => std::env::remove_var("DATABASE_URL_V2"),
            }
            match old_schema {
                Some(value) => std::env::set_var("DATABASE_SCHEMA_V2", value),
                None => std::env::remove_var("DATABASE_SCHEMA_V2"),
            }
        }
    }
}
