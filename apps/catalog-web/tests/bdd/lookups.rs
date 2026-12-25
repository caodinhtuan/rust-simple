use super::support::*;
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;
use serde_json::json;
use std::time::{Duration, Instant};

const CATEGORY_OPTIONS_READY: &str = r#"
  [...document.querySelectorAll('main [role=option]')].length === 21
    && document.querySelector('main input[aria-label="Category filter"]')
      ?.getAttribute('aria-busy') === 'false'
"#;

async fn until(client: &fantoccini::Client, expression: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if client
            .execute_versioned(&format!("return Boolean({expression})"), vec![])
            .await
            .unwrap()
            == json!(true)
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "condition not reached: {expression}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[given(
    "121 isolated category choices and a product using the last choice exist"
)]
async fn fixtures(world: &mut CatalogWebWorld) {
    open_browser(world, "/products").await;
    for index in 1..=121 {
        let category = api(
            world,
            "POST",
            "/api/v1/categories",
            json!({"name":world.name(&format!("choice-{index:03}"))}),
        )
        .await;
        world.fixtures.category = category["id"].as_i64().unwrap();
    }
    world.saved_id = api(
        world,
        "POST",
        "/api/v1/products",
        json!({
            "category_id": world.fixtures.category,
            "brand_id": null,
            "sku": format!("LOOKUP-{}", world.token),
            "name": world.name("lookup-product"),
            "price_vnd": 1_000,
            "status": "active",
        }),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    go(world, "/products").await;
}

#[when("I search and select the last category in the product filter")]
async fn search(world: &mut CatalogWebWorld) {
    choose(world.client(), "Category filter", &world.name("choice-121")).await;
    click(world.client(), "Apply filters").await;
}

#[then("that product is the only matching filtered record")]
async fn filtered(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), "Showing 1 / 1 record").await;
    wait_for_text(world.client(), &world.name("lookup-product")).await;
    assert!(
        world
            .client()
            .current_url()
            .await
            .unwrap()
            .query()
            .unwrap()
            .contains(&format!("category_id={}", world.fixtures.category))
    );
    go(world, &format!("/products/{}", world.saved_id)).await;
    wait_for_text(world.client(), &world.name("lookup-product")).await;
}

#[when("the selected category label request fails while opening edit")]
async fn fail_label(world: &mut CatalogWebWorld) {
    world.client().execute_versioned(r#"
      window.__bddFetch = window.fetch;
      window.fetch = (input, options) => {
        const url = new URL(typeof input === 'string' ? input : input.url, location.href);
        if (url.pathname === '/api/v1/lookups/categories' && url.searchParams.has('ids')) {
          const body = {
            error: {
              code: 'unavailable',
              message: 'Selected category temporarily unavailable',
            },
          };
          return Promise.resolve(new Response(JSON.stringify(body), {
            status: 503,
            headers: {'Content-Type': 'application/json'},
          }));
        }
        return window.__bddFetch(input, options);
      };
    "#,vec![]).await.unwrap();
    click(world.client(), "Edit").await;
}

#[then(
    "the form reports the label failure and Retry restores the selected name"
)]
async fn recover(world: &mut CatalogWebWorld) {
    let alert = element(
        world.client(),
        Locator::XPath(
            "//main//p[@role='alert'][contains(.,'Selected category temporarily unavailable')]",
        ),
    )
    .await;
    world
        .client()
        .execute_versioned("window.fetch=window.__bddFetch", vec![])
        .await
        .unwrap();
    alert
        .find(Locator::Css("button"))
        .await
        .unwrap()
        .click()
        .await
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let input = element(
            world.client(),
            Locator::XPath("//main//label[starts-with(normalize-space(.),'Category')]//input"),
        )
        .await;
        if input.prop("value").await.unwrap().as_deref()
            == Some(world.name("choice-121").as_str())
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "selected category did not hydrate after Retry"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        world
            .client()
            .find_all(Locator::Css("main p[role='alert']"))
            .await
            .unwrap()
            .is_empty()
    );
    world.client().refresh().await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let input = element(
            world.client(),
            Locator::XPath("//main//label[starts-with(normalize-space(.),'Category')]//input"),
        )
        .await;
        if input.prop("value").await.unwrap().as_deref()
            == Some(world.name("choice-121").as_str())
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "selected category did not survive reload"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[when("I load another page of matching category choices")]
async fn load_more(world: &mut CatalogWebWorld) {
    let input = element(
        world.client(),
        Locator::Css("main input[aria-label='Category filter']"),
    )
    .await;
    // The list initially disables filters while its first API read completes.
    let ready = Instant::now() + Duration::from_secs(20);
    while !input.is_enabled().await.unwrap()
        || !input.is_displayed().await.unwrap()
    {
        assert!(
            Instant::now() < ready,
            "category filter did not become interactive"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    input.click().await.unwrap();
    input.send_keys(&world.token).await.unwrap();
    until(world.client(), CATEGORY_OPTIONS_READY).await;
    element(
        world.client(),
        Locator::XPath("//button[normalize-space(.)='Load more']"),
    )
    .await;
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let button = element(
            world.client(),
            Locator::XPath("//button[normalize-space(.)='Load more']"),
        )
        .await;
        if button.is_enabled().await.unwrap() {
            button.click().await.unwrap();
            break;
        }
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while world
        .client()
        .find_all(Locator::Css("[role=option]"))
        .await
        .unwrap()
        .len()
        < 41
        || world
            .client()
            .execute_versioned(
                "return document.querySelector('main input[aria-label=\"Category filter\"]')?.getAttribute('aria-busy')!=='false'",
                vec![],
            )
            .await
            .unwrap()
            == json!(true)
    {
        assert!(
            Instant::now() < deadline,
            "second lookup page did not append"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[then("the category choices contain no duplicate labels")]
async fn distinct_options(world: &mut CatalogWebWorld) {
    let mut names = std::collections::HashSet::new();
    for option in world
        .client()
        .find_all(Locator::Css("[role=option]"))
        .await
        .unwrap()
    {
        assert!(
            names.insert(option.text().await.unwrap()),
            "duplicate category across lookup pages"
        );
    }
    element(
        world.client(),
        Locator::Css("main input[role=combobox][aria-expanded=true]"),
    )
    .await
    .send_keys("\u{e00c}")
    .await
    .unwrap();
    element(world.client(), Locator::Css("main h1"))
        .await
        .click()
        .await
        .unwrap();
}
