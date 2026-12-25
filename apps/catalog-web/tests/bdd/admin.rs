use super::support::*;
use crate::CatalogWebWorld;
use cucumber::{given, then};
use fantoccini::Locator;
use serde_json::json;

#[given("the admin build is open on Products")]
async fn open(world: &mut CatalogWebWorld) {
    open_browser(world, "/products").await;
    element(
        world.client(),
        Locator::XPath("//main//button[normalize-space(.)='Add product']"),
    )
    .await;
}

#[then("Source and Performance links are absent from navigation")]
async fn navigation(world: &mut CatalogWebWorld) {
    assert!(
        world
            .client()
            .find_all(Locator::Css("a[href='/source'],a[href='/performance']"))
            .await
            .unwrap()
            .is_empty()
    );
}

#[then("their direct URLs show the not found screen")]
async fn routes(world: &mut CatalogWebWorld) {
    for path in ["/source", "/performance"] {
        go(world, path).await;
        wait_for_text(world.client(), "Page not found").await;
    }
}

#[then("the admin API does not expose learning endpoints")]
async fn api_hidden(world: &mut CatalogWebWorld) {
    let status = world
        .client()
        .execute_async_versioned(
            "const done=arguments[1];
            fetch(arguments[0])
            .then(r=>done(r.status))
            .catch(e=>done(String(e)))",
            vec![json!(format!("{}/api/v1/learning/chapters", world.api_url))],
        )
        .await
        .unwrap();
    assert_eq!(status, json!(404));
    let version = std::env::var("CATALOG_BDD_API_VERSION")
        .unwrap_or_else(|_| "v1".into());
    let document = api(
        world,
        "GET",
        &format!("/api-docs/{version}/openapi.json"),
        json!(null),
    )
    .await;
    assert!(
        !document["paths"]
            .as_object()
            .unwrap()
            .keys()
            .any(|path| path.contains("/learning/"))
    );
}
