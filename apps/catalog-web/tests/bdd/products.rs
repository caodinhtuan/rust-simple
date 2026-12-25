use super::{fixtures, support::*};
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;
use serde_json::json;

const TAG_PICKER_INPUT_CURSOR: &str = r#"
  return getComputedStyle(
    document.querySelector('section[aria-labelledby=product-tags-heading] input')
  ).cursor
"#;

const TAG_PICKER_KEEPS_FOCUS: &str = r#"
  return document.activeElement === document.querySelector(
    'section[aria-labelledby=product-tags-heading] input'
  )
"#;

const FAIL_FIRST_TAG_WRITE: &str = r#"
  const [failure] = arguments;
  const original = window.fetch;
  window.__partialCreates = 0;
  window.__partialUpdates = 0;
  window.__partialTags = 0;

  window.fetch = (input, options) => {
    const path = new URL(typeof input === 'string' ? input : input.url, location.href).pathname;
    const method = options?.method || input.method || 'GET';
    if (method === 'POST' && path === '/api/v1/products') window.__partialCreates++;
    if (method === 'PUT' && /^\/api\/v1\/products\/\d+$/.test(path)) window.__partialUpdates++;

    if (method === 'PUT' && path.endsWith('/tags') && window.__partialTags++ === 0) {
      if (failure === 'network') {
        return Promise.reject(new TypeError('BDD tag transport failure'));
      }
      const body = {error: {code: 'unavailable', message: 'BDD tag write unavailable'}};
      return Promise.resolve(new Response(JSON.stringify(body), {
        status: 503,
        headers: {'Content-Type': 'application/json'},
      }));
    }

    return original(input, options);
  };
"#;

#[given("isolated category brand and tag choices exist")]
async fn choices(world: &mut CatalogWebWorld) {
    open_browser(world, "/products").await;
    fixtures::catalog(world).await;
}

async fn tag_picker_prompt(world: &CatalogWebWorld) {
    let input = element(
        world.client(),
        Locator::Css("section[aria-labelledby='product-tags-heading'] input"),
    )
    .await;
    assert_eq!(input.prop("value").await.unwrap().as_deref(), Some(""));
    assert_eq!(
        world
            .client()
            .execute_versioned(TAG_PICKER_INPUT_CURSOR, vec![])
            .await
            .unwrap(),
        json!("pointer")
    );
    assert_eq!(
        input.attr("placeholder").await.unwrap().as_deref(),
        Some("Search tags to add...")
    );
    let list_id = input.attr("aria-controls").await.unwrap().unwrap();
    // Second click follows Escape with focus still on the same input.
    for _ in 0..2 {
        input.click().await.unwrap();
        element(world.client(), Locator::Id(&list_id)).await;
        assert_eq!(
            input.attr("aria-expanded").await.unwrap().as_deref(),
            Some("true")
        );
        for option in world
            .client()
            .find_all(Locator::Css("[role=listbox] [role=option]"))
            .await
            .unwrap()
        {
            assert_ne!(
                option.text().await.unwrap(),
                "None",
                "tag picker adds records, without a None option"
            );
        }
        input.send_keys("\u{e00c}").await.unwrap();
    }
}

async fn prepare_product(world: &CatalogWebWorld) {
    click(world.client(), "Add product").await;
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(20);
    while world.client().current_url().await.unwrap().path() != "/products/new"
    {
        assert!(
            std::time::Instant::now() < deadline,
            "Add product did not open the new-product form"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    choose(world.client(), "Category", &world.name("category")).await;
    choose(world.client(), "Brand", &world.name("brand")).await;
    fill(world.client(), "sku", &format!("BDD-{}", world.token)).await;
    fill(world.client(), "name", &world.name("product")).await;
    fill(world.client(), "price_vnd", "125000").await;
    element(
        world.client(),
        Locator::Css("section[aria-labelledby='product-tags-heading'] input"),
    )
    .await
    .click()
    .await
    .unwrap();
    element(
        world.client(),
        Locator::Css("section[aria-labelledby='product-tags-heading'] input"),
    )
    .await
    .send_keys(&world.name("tag"))
    .await
    .unwrap();
    choose_open_option(world.client(), &world.name("tag")).await;
    tag_picker_prompt(world).await;
}

#[when("I create a product with those choices through the form")]
async fn create(world: &mut CatalogWebWorld) {
    prepare_product(world).await;
    submit(world.client()).await;
    world.saved_id = detail_id(world, "products").await;
}

#[then("the saved product displays its category brand tag and price")]
async fn saved(world: &mut CatalogWebWorld) {
    for text in [
        world.name("product"),
        world.name("category"),
        world.name("brand"),
        world.name("tag"),
        "125,000".into(),
    ] {
        wait_for_text(world.client(), &text).await;
    }
    let product = api(
        world,
        "GET",
        &format!("/api/v1/products/{}", world.saved_id),
        json!(null),
    )
    .await;
    assert_eq!(product["category_id"], world.fixtures.category);
    assert_eq!(product["brand_id"], world.fixtures.brand);
}

#[when("I edit the product name and price")]
async fn edit(world: &mut CatalogWebWorld) {
    // Hold the initial edit GET so this test cannot rely on a fast local API.
    world
        .client()
        .execute_versioned(
            r#"
      const [path] = arguments;
      const original = window.fetch;
      window.__bddHoldEdit = true;
      window.fetch = (...args) => {
        const input = args[0];
        const url = new URL(typeof input === 'string' ? input : input.url, location.href);
        const method = args[1]?.method || input.method || 'GET';
        if (window.__bddHoldEdit && method === 'GET' && url.pathname === path) {
          return new Promise(resolve => { window.__bddReleaseEdit = () => {
            window.__bddHoldEdit = false; resolve(original(...args));
          }; });
        }
        return original(...args);
      };
    "#,
            vec![json!(format!("/api/v1/products/{}", world.saved_id))],
        )
        .await
        .unwrap();
    click(world.client(), "Edit").await;
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(20);
    while world
        .client()
        .execute_versioned(
            "return typeof window.__bddReleaseEdit === 'function'",
            vec![],
        )
        .await
        .unwrap()
        != json!(true)
    {
        assert!(
            std::time::Instant::now() < deadline,
            "edit GET did not start"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    for field in ["name", "sku", "price_vnd"] {
        assert!(
            !element(
                world.client(),
                Locator::Css(&format!("[data-testid='field-{field}']"))
            )
            .await
            .is_enabled()
            .await
            .unwrap(),
            "{field} must be disabled while loading initial edit data"
        );
    }
    world
        .client()
        .execute_versioned("window.__bddReleaseEdit()", vec![])
        .await
        .unwrap();
    fill(world.client(), "name", &world.name("product-edited")).await;
    fill(world.client(), "price_vnd", "250000").await;
    tag_picker_prompt(world).await;
    submit(world.client()).await;
    wait_for_text(world.client(), &world.name("product-edited")).await;
}

#[then("reloading the product detail keeps the changes")]
async fn edited(world: &mut CatalogWebWorld) {
    go(world, &format!("/products/{}", world.saved_id)).await;
    for text in
        [world.name("product-edited"), world.name("tag"), "250,000".into()]
    {
        wait_for_text(world.client(), &text).await;
    }
}

#[when("I delete the saved product with confirmation")]
async fn delete_product(world: &mut CatalogWebWorld) {
    click(world.client(), "Delete record").await;
    element(
        world.client(),
        Locator::XPath("//*[@role='alertdialog']//button[normalize-space(.)='Delete record']"),
    )
    .await
    .click()
    .await
    .unwrap();
}

#[then("the product list no longer displays the saved product")]
async fn product_absent(world: &mut CatalogWebWorld) {
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(20);
    while world.client().current_url().await.unwrap().path() != "/products" {
        assert!(
            std::time::Instant::now() < deadline,
            "product delete did not return to list"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let text = element(world.client(), Locator::Css("main"))
        .await
        .text()
        .await
        .unwrap();
    assert!(!text.contains(&world.name("product-edited")));
}

#[given("isolated active and inactive products exist")]
async fn filter_fixtures(world: &mut CatalogWebWorld) {
    choices(world).await;
    fixtures::product(
        world,
        "active-product",
        world.fixtures.category,
        "active",
    )
    .await;
    fixtures::product(
        world,
        "inactive-product",
        world.fixtures.other_category,
        "inactive",
    )
    .await;
    go(world, "/products").await;
}

#[when("I search Products by the unique fixture text")]
async fn search(world: &mut CatalogWebWorld) {
    element(world.client(), Locator::Css("[role='search'] input"))
        .await
        .send_keys(&world.token)
        .await
        .unwrap();
    click(world.client(), "Apply filters").await;
}

#[then("both fixture products are listed")]
async fn both(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), &world.name("active-product")).await;
    wait_for_text(world.client(), &world.name("inactive-product")).await;
    wait_for_text(world.client(), "Showing").await;
}

#[when("I filter by the active category and active status")]
async fn filter_active(world: &mut CatalogWebWorld) {
    choose(world.client(), "Category filter", &world.name("category")).await;
    choose(world.client(), "Status filter", "Active").await;
    click(world.client(), "Apply filters").await;
}

#[then("only the active fixture product is listed")]
async fn active(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), "Showing 1 / 1 record").await;
    let text = element(world.client(), Locator::Css("tbody"))
        .await
        .text()
        .await
        .unwrap();
    assert!(text.contains(&world.name("active-product")));
    assert!(!text.contains(&world.name("inactive-product")));
}

#[when("I clear the category and filter inactive products")]
async fn filter_inactive(world: &mut CatalogWebWorld) {
    choose(world.client(), "Category filter", "All categories").await;
    choose(world.client(), "Status filter", "Inactive").await;
    click(world.client(), "Apply filters").await;
}

#[then("only the inactive fixture product is listed after reload")]
async fn inactive(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), &world.name("inactive-product")).await;
    world.client().back().await.unwrap();
    wait_for_text(world.client(), &world.name("active-product")).await;
    world.client().forward().await.unwrap();
    wait_for_text(world.client(), &world.name("inactive-product")).await;
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), "Showing 1 / 1 record").await;
    let text = element(world.client(), Locator::Css("tbody"))
        .await
        .text()
        .await
        .unwrap();
    assert!(text.contains(&world.name("inactive-product")));
    assert!(!text.contains(&world.name("active-product")));
    let url = world.client().current_url().await.unwrap();
    assert!(url.query().unwrap().contains("status=inactive"));
    assert!(url.query().unwrap().contains(&world.token));
}

#[when("I replace the product tags and then clear all tags")]
async fn replace_tags(world: &mut CatalogWebWorld) {
    let replacement = world.name("replacement-tag");
    let replacement_id = api(
        world,
        "POST",
        "/api/v1/tags",
        json!({"name":replacement}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    click(world.client(), "Edit").await;
    element(
        world.client(),
        Locator::Css("section[aria-labelledby='product-tags-heading'] button[aria-label]"),
    )
    .await
    .click()
    .await
    .unwrap();
    let input = element(
        world.client(),
        Locator::Css("section[aria-labelledby='product-tags-heading'] input"),
    )
    .await;
    input.click().await.unwrap();
    input.send_keys(&replacement).await.unwrap();
    choose_open_option(world.client(), &replacement).await;
    tag_picker_prompt(world).await;
    submit(world.client()).await;
    // The selected chip is already visible in the edit form. Wait for the completed
    // save/navigation before reading persisted tags, especially on a slow database.
    assert_eq!(detail_id(world, "products").await, world.saved_id);
    wait_for_text(world.client(), &replacement).await;
    let tags = api(
        world,
        "GET",
        &format!("/api/v1/products/{}/tags", world.saved_id),
        json!(null),
    )
    .await;
    assert_eq!(tags.as_array().unwrap().len(), 1);
    assert_eq!(tags[0]["id"], replacement_id);
    click(world.client(), "Edit").await;
    element(
        world.client(),
        Locator::Css("section[aria-labelledby='product-tags-heading'] button[aria-label]"),
    )
    .await
    .click()
    .await
    .unwrap();
    submit(world.client()).await;
    wait_for_text(world.client(), &world.name("product-edited")).await;
}

#[then("the product has no tags after reload")]
async fn no_tags(world: &mut CatalogWebWorld) {
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), &world.name("product-edited")).await;
    assert_eq!(
        api(
            world,
            "GET",
            &format!("/api/v1/products/{}/tags", world.saved_id),
            json!(null)
        )
        .await,
        json!([])
    );
    click(world.client(), "Edit").await;
    element(world.client(), Locator::Css("main button[type='submit']")).await;
    assert!(
        world
            .client()
            .find_all(Locator::Css(
                "section[aria-labelledby='product-tags-heading'] button[aria-label]"
            ))
            .await
            .unwrap()
            .is_empty()
    );
    go(world, &format!("/products/{}", world.saved_id)).await;
    wait_for_text(world.client(), &world.name("product-edited")).await;
}

#[when(expr = "I submit a {string} product whose tags fail with {string}")]
async fn partial_save(
    world: &mut CatalogWebWorld,
    mode: String,
    failure: String,
) {
    assert!(matches!(mode.as_str(), "create" | "edit"));
    assert!(matches!(failure.as_str(), "503" | "network"));
    if mode == "edit" {
        create(world).await;
        wait_for_text(world.client(), &world.name("tag")).await;
        click(world.client(), "Edit").await;
        fill(world.client(), "name", &world.name("partial-edited")).await;
        element(
            world.client(),
            Locator::Css("section[aria-labelledby='product-tags-heading'] button[aria-label]"),
        )
        .await
        .click()
        .await
        .unwrap();
    } else {
        prepare_product(world).await;
    }
    world
        .client()
        .execute_versioned(FAIL_FIRST_TAG_WRITE, vec![json!(failure)])
        .await
        .unwrap();
    submit(world.client()).await;
}

#[then(
    expr = "the partial {string} save keeps one product and the unsaved tag selection"
)]
async fn partial_retained(world: &mut CatalogWebWorld, mode: String) {
    wait_for_text(
        world.client(),
        "Product saved, but its tags could not be updated",
    )
    .await;
    let products = api(
        world,
        "GET",
        &format!("/api/v1/products?q={}", world.token),
        json!(null),
    )
    .await;
    assert_eq!(products["pagination"]["total"], 1);
    let id = products["data"][0]["id"].as_i64().unwrap();
    if mode == "edit" {
        assert_eq!(id, world.saved_id);
    }
    world.saved_id = id;
    assert_eq!(
        world
            .client()
            .find_all(Locator::Css(
                "section[aria-labelledby='product-tags-heading'] button[aria-label]"
            ))
            .await
            .unwrap()
            .len(),
        if mode == "edit" { 0 } else { 1 }
    );
    assert_eq!(
        world.client().current_url().await.unwrap().path(),
        if mode == "edit" {
            format!("/products/{id}/edit")
        } else {
            "/products/new".into()
        }
    );
}

#[when("I correct the product name and retry through the error action")]
async fn retry_partial(world: &mut CatalogWebWorld) {
    fill(world.client(), "name", &world.name("retry-corrected")).await;
    click(world.client(), "Retry").await;
    assert_eq!(detail_id(world, "products").await, world.saved_id);
    wait_for_text(world.client(), &world.name("retry-corrected")).await;
}

#[then(
    expr = "the {string} retry uses the same product and persists its desired tags"
)]
async fn partial_recovered(world: &mut CatalogWebWorld, mode: String) {
    let counts = world
        .client()
        .execute_versioned(
            "return {creates: window.__partialCreates, updates: window.__partialUpdates, tags: window.__partialTags}",
            vec![],
        )
        .await
        .unwrap();
    assert_eq!(counts["creates"], if mode == "edit" { 0 } else { 1 });
    assert_eq!(counts["updates"], if mode == "edit" { 2 } else { 1 });
    assert_eq!(counts["tags"], 2);
    let products = api(
        world,
        "GET",
        &format!("/api/v1/products?q={}", world.token),
        json!(null),
    )
    .await;
    assert_eq!(products["pagination"]["total"], 1);
    let tags = api(
        world,
        "GET",
        &format!("/api/v1/products/{}/tags", world.saved_id),
        json!(null),
    )
    .await;
    if mode == "edit" {
        assert_eq!(tags, json!([]));
    } else {
        assert_eq!(tags[0]["id"], world.fixtures.tag);
    }
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), &world.name("retry-corrected")).await;
}

#[when("I add two product tags by clicking the already focused picker again")]
async fn add_tags_without_blur(world: &mut CatalogWebWorld) {
    let second_label = world.name("second-tag");
    let second_id =
        api(world, "POST", "/api/v1/tags", json!({"name":second_label})).await
            ["id"]
            .as_i64()
            .unwrap();
    prepare_product(world).await;
    let input = element(
        world.client(),
        Locator::Css("section[aria-labelledby='product-tags-heading'] input"),
    )
    .await;
    assert_eq!(
        world
            .client()
            .execute_versioned(TAG_PICKER_KEEPS_FOCUS, vec![])
            .await
            .unwrap(),
        json!(true)
    );
    input.click().await.unwrap();
    input.send_keys(&second_label).await.unwrap();
    choose_open_option(world.client(), &second_label).await;
    // Pointer selection prevents mousedown blur: click again without moving focus.
    assert_eq!(
        world
            .client()
            .execute_versioned(TAG_PICKER_KEEPS_FOCUS, vec![])
            .await
            .unwrap(),
        json!(true)
    );
    input.click().await.unwrap();
    let list = input.attr("aria-controls").await.unwrap().unwrap();
    element(world.client(), Locator::Id(&list)).await;
    assert_eq!(
        input.attr("aria-expanded").await.unwrap().as_deref(),
        Some("true")
    );
    input.send_keys("\u{e00c}").await.unwrap();
    submit(world.client()).await;
    world.saved_id = detail_id(world, "products").await;
    let tags = api(
        world,
        "GET",
        &format!("/api/v1/products/{}/tags", world.saved_id),
        json!(null),
    )
    .await;
    let ids = tags
        .as_array()
        .unwrap()
        .iter()
        .map(|tag| tag["id"].as_i64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&world.fixtures.tag) && ids.contains(&second_id));
}
