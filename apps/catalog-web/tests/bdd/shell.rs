use super::support::*;
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;
use serde_json::json;

const SHELL_ACCESSIBILITY_AUDIT: &str = r#"
  return {
    overflow: document.documentElement.scrollWidth > innerWidth,
    heading: document.querySelector('main h1, main h2')?.textContent,
    unnamed: [...document.querySelectorAll('header button, nav a, main button')]
      .filter(element =>
        element.getBoundingClientRect().width
        && !element.textContent.trim()
        && !element.getAttribute('aria-label')
        && !element.getAttribute('aria-labelledby')
      )
      .map(element => element.outerHTML),
  };
"#;

#[given("the Catalog Web shell is open")]
async fn open(world: &mut CatalogWebWorld) {
    open_browser(world, "/products").await;
}

#[when("I enable dark mode and select Vietnamese")]
async fn preferences(world: &mut CatalogWebWorld) {
    element(world.client(), Locator::Css("header button[aria-pressed]"))
        .await
        .click()
        .await
        .unwrap();
    element(world.client(), Locator::Css("header label input"))
        .await
        .click()
        .await
        .unwrap();
    choose_open_option(world.client(), "Tiếng Việt").await;
    element(
        world.client(),
        Locator::Css("html[lang='vi'][data-theme='dark']"),
    )
    .await;
}

#[then(
    "commerce list screens retain theme locale and accessible navigation after reload"
)]
async fn screens(world: &mut CatalogWebWorld) {
    for path in [
        "/products",
        "/categories",
        "/brands",
        "/tags",
        "/customers",
        "/warehouses",
        "/orders",
        "/inventory",
    ] {
        go(world, path).await;
        element(
            world.client(),
            Locator::Css("html[lang='vi'][data-theme='dark']"),
        )
        .await;
        element(
            world.client(),
            Locator::Css("nav[aria-label] a[aria-current='page']"),
        )
        .await;
        let audit = world
            .client()
            .execute_versioned(SHELL_ACCESSIBILITY_AUDIT, vec![])
            .await
            .unwrap();
        assert_eq!(audit["overflow"], json!(false), "{path}: {audit}");
        assert_eq!(audit["unnamed"], json!([]), "{path}: {audit}");
        assert!(
            !audit["heading"]
                .as_str()
                .unwrap()
                .contains("Route not found")
        );
    }
}

#[when("I navigate through the mobile sidebar")]
async fn mobile(world: &mut CatalogWebWorld) {
    world.client().set_window_size(390, 844).await.unwrap();
    element(
        world.client(),
        Locator::Css("header button[aria-expanded='false']"),
    )
    .await
    .click()
    .await
    .unwrap();
    element(
        world.client(),
        Locator::Css("header button[aria-expanded='true']"),
    )
    .await;
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        for link in world
            .client()
            .find_all(Locator::Css("nav a[href='/products']"))
            .await
            .unwrap()
        {
            if link.is_displayed().await.unwrap()
                && link.is_enabled().await.unwrap()
            {
                link.click().await.unwrap();
                return;
            }
        }
        assert!(
            std::time::Instant::now() < deadline,
            "visible Products link in the mobile sidebar"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

#[then("the sidebar closes and the destination fits the viewport")]
async fn destination(world: &mut CatalogWebWorld) {
    element(
        world.client(),
        Locator::Css("header button[aria-expanded='false']"),
    )
    .await;
    element(world.client(), Locator::Css("main [role='search']")).await;
    assert_eq!(
        world.client().current_url().await.unwrap().path(),
        "/products"
    );
    assert_eq!(
        world
            .client()
            .execute_versioned(
                "return document.documentElement.scrollWidth <= innerWidth",
                vec![]
            )
            .await
            .unwrap(),
        json!(true)
    );
    world.client().refresh().await.unwrap();
    element(
        world.client(),
        Locator::Css("html[lang='vi'][data-theme='dark']"),
    )
    .await;
}
