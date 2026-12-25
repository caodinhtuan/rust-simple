use cucumber::{World as _, given};
use fantoccini::Client;
use std::time::{SystemTime, UNIX_EPOCH};

#[path = "bdd/mod.rs"]
mod bdd;

#[derive(Debug, Default)]
struct Fixtures {
    category: i64,
    other_category: i64,
    brand: i64,
    tag: i64,
    product: i64,
    customer: i64,
    address: i64,
    warehouse: i64,
}

#[derive(Debug, cucumber::World)]
#[world(init = Self::new)]
struct CatalogWebWorld {
    step_delay: std::time::Duration,
    client: Option<Client>,
    app_url: String,
    api_url: String,
    token: String,
    category_name: String,
    updated_category_name: String,
    saved_id: i64,
    fixtures: Fixtures,
    accessibility_records: Vec<String>,
    locale_assets: Vec<(std::path::PathBuf, Option<Vec<u8>>)>,
}

impl CatalogWebWorld {
    fn new() -> Self {
        assert_eq!(
            std::env::var("CATALOG_BDD_DISPOSABLE").as_deref(),
            Ok("1"),
            "browser scenarios write data: use scripts/test-browser.sh with an isolated test environment"
        );
        let token = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
            .to_string();
        Self {
            step_delay: bdd::delay::parse_delay(
                std::env::var("CATALOG_BDD_STEP_DELAY_MS").ok().as_deref(),
            ),
            client: None,
            app_url: std::env::var("CATALOG_WEB_BASE_URL")
                .expect("set CATALOG_WEB_BASE_URL to the disposable test web"),
            api_url: std::env::var("CATALOG_BDD_API_URL")
                .expect("set CATALOG_BDD_API_URL to the disposable test API"),
            category_name: format!("bdd-category-{token}"),
            updated_category_name: format!("bdd-category-edited-{token}"),
            token,
            saved_id: 0,
            fixtures: Fixtures::default(),
            accessibility_records: Vec::new(),
            locale_assets: Vec::new(),
        }
    }

    fn client(&self) -> &Client {
        self.client.as_ref().expect("browser is open")
    }
    fn name(&self, kind: &str) -> String {
        format!("bdd-{kind}-{}", self.token)
    }
}

#[given("the Catalog Web app is open on Categories")]
async fn open_categories(world: &mut CatalogWebWorld) {
    bdd::support::open_browser(world, "/categories").await;
}

#[tokio::main]
async fn main() {
    assert_eq!(
        std::env::var("CATALOG_BDD_DISPOSABLE").as_deref(),
        Ok("1"),
        "Use scripts/test-browser.sh: Cucumber requires a disposable database"
    );
    let delay = bdd::delay::parse_delay(
        std::env::var("CATALOG_BDD_STEP_DELAY_MS").ok().as_deref(),
    );
    let steps = if delay.is_zero() {
        CatalogWebWorld::collection()
    } else {
        eprintln!(
            "BDD slow motion: {} ms after each executed step",
            delay.as_millis()
        );
        bdd::slow_motion::collection()
    };
    CatalogWebWorld::cucumber()
        .steps(steps)
        .max_concurrent_scenarios(1)
        .after(
            |feature, _, scenario, _, world: Option<&mut CatalogWebWorld>| {
                Box::pin(async move {
                    if let Some(world) = world {
                        let feature_name = feature
                            .path
                            .as_deref()
                            .and_then(|path| path.file_stem())
                            .and_then(|name| name.to_str())
                            .unwrap_or(&feature.name);
                        bdd::support::save_artifacts(
                            world,
                            feature_name,
                            &scenario.name,
                        )
                        .await;
                        bdd::accessibility::cleanup(world).await;
                        bdd::locale::cleanup(world);
                        if let Some(client) = world.client.take() {
                            let _ = client.close().await;
                        }
                    }
                })
            },
        )
        .run_and_exit(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/features"))
        .await;
}
