use super::support::*;
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;
use serde_json::json;

#[when("I submit a category with an empty name and a description")]
async fn empty(world: &mut CatalogWebWorld) {
    go(world, "/categories/new").await;
    fill(
        world.client(),
        "description",
        &world.name("keep-description"),
    )
    .await;
    submit(world.client()).await;
}

#[then("the name field is invalid and the description is retained")]
async fn invalid(world: &mut CatalogWebWorld) {
    element(
        world.client(),
        Locator::Css("[data-testid='field-name'][aria-invalid='true']"),
    )
    .await;
    assert_eq!(
        element(
            world.client(),
            Locator::Css("[data-testid='field-description']")
        )
        .await
        .prop("value")
        .await
        .unwrap()
        .unwrap(),
        world.name("keep-description")
    );
    assert_eq!(
        world.client().current_url().await.unwrap().path(),
        "/categories/new"
    );
}

#[given("an isolated existing category is open")]
async fn existing(world: &mut CatalogWebWorld) {
    open_browser(world, "/categories").await;
    world.saved_id = api(
        world,
        "POST",
        "/api/v1/categories",
        json!({"name":world.category_name,"description":null}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    go(world, &format!("/categories/{}", world.saved_id)).await;
    wait_for_text(world.client(), &world.category_name).await;
}

#[when("I try creating a category with the same name")]
async fn duplicate(world: &mut CatalogWebWorld) {
    go(world, "/categories/new").await;
    fill(world.client(), "name", &world.category_name).await;
    fill(
        world.client(),
        "description",
        &world.name("keep-description"),
    )
    .await;
    submit(world.client()).await;
}

#[then("the form reports a save error and keeps my input")]
async fn retained(world: &mut CatalogWebWorld) {
    let error =
        element(world.client(), Locator::Css("main [role='alert']")).await;
    assert!(!error.text().await.unwrap().is_empty());
    assert_eq!(
        element(world.client(), Locator::Css("[data-testid='field-name']"))
            .await
            .prop("value")
            .await
            .unwrap()
            .unwrap(),
        world.category_name
    );
    assert_eq!(
        element(
            world.client(),
            Locator::Css("[data-testid='field-description']")
        )
        .await
        .prop("value")
        .await
        .unwrap()
        .unwrap(),
        world.name("keep-description")
    );
}

#[when("I correct the category name and save again")]
async fn correct(world: &mut CatalogWebWorld) {
    fill(world.client(), "name", &world.updated_category_name).await;
    submit(world.client()).await;
    world.saved_id = detail_id(world, "categories").await;
}

#[then("the corrected category is saved")]
async fn corrected(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), &world.updated_category_name).await;
}

#[when("I try deleting that category while a product references it")]
async fn conflict(world: &mut CatalogWebWorld) {
    api(
        world,
        "POST",
        "/api/v1/products",
        json!({
            "category_id": world.saved_id,
            "brand_id": null,
            "sku": format!("FK-{}", world.token),
            "name": world.name("dependent"),
            "price_vnd": 1,
            "status": "active",
        }),
    )
    .await;
    click(world.client(), "Delete record").await;
    confirm_delete(world).await;
}

async fn confirm_delete(world: &CatalogWebWorld) {
    element(
        world.client(),
        Locator::XPath("//*[@role='alertdialog']//button[normalize-space(.)='Delete record']"),
    )
    .await
    .click()
    .await
    .unwrap();
}

#[then("the dialog reports a conflict and the category remains after reload")]
async fn conflict_visible(world: &mut CatalogWebWorld) {
    let error = element(
        world.client(),
        Locator::Css("[role='alertdialog'] [role='alert']"),
    )
    .await;
    assert!(!error.text().await.unwrap().is_empty());
    element(
        world.client(),
        Locator::XPath(
            "//*[@role='alertdialog']//button[normalize-space(.)='Cancel']",
        ),
    )
    .await
    .click()
    .await
    .unwrap();
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), &world.updated_category_name).await;
}

#[when(expr = "I open category detail with identifier {string}")]
async fn open_id(world: &mut CatalogWebWorld, id: String) {
    go(world, &format!("/categories/{id}")).await;
}

#[then("the detail shows an error instead of editable data")]
async fn missing(world: &mut CatalogWebWorld) {
    let error =
        element(world.client(), Locator::Css("main [role='alert']")).await;
    assert!(!error.text().await.unwrap().is_empty());
    assert!(
        !world.client().title().await.unwrap().contains("invalid"),
        "invalid route identifier must not appear in the browser title"
    );
    assert!(
        world
            .client()
            .find_all(Locator::Css("main dl, main input"))
            .await
            .unwrap()
            .is_empty()
    );
}

#[when(expr = "a {string} failure interrupts its delete request")]
async fn interrupted(world: &mut CatalogWebWorld, failure: String) {
    // Controlled browser transport faults only; no API code or live service is changed.
    world.client().execute_versioned(r#"
      const [path, kind] = arguments;
      window.__bddFetch = window.fetch;
      window.fetch = (input, options) => {
        const url = new URL(typeof input === 'string' ? input : input.url, location.href);
        const method = options?.method || input.method || 'GET';
        if (url.pathname === path && method.toUpperCase() === 'DELETE') {
          if (kind === 'network') return Promise.reject(new TypeError('BDD simulated network failure'));
          const body = {
            error: {
              code: 'service_unavailable',
              message: 'BDD temporary server failure',
            },
          };
          return Promise.resolve(new Response(JSON.stringify(body), {
            status: 503,
            headers: {'Content-Type': 'application/json'},
          }));
        }
        return window.__bddFetch(input, options);
      };
    "#,vec![json!(format!("/api/v1/categories/{}",world.saved_id)),json!(failure)]).await.unwrap();
    click(world.client(), "Delete record").await;
    confirm_delete(world).await;
}

#[then("the delete dialog displays the failure and allows cancellation")]
async fn delete_error(world: &mut CatalogWebWorld) {
    let error = element(
        world.client(),
        Locator::Css("[role='alertdialog'] [role='alert']"),
    )
    .await;
    assert!(!error.text().await.unwrap().is_empty());
    let cancel = element(
        world.client(),
        Locator::XPath(
            "//*[@role='alertdialog']//button[normalize-space(.)='Cancel']",
        ),
    )
    .await;
    assert!(cancel.is_enabled().await.unwrap());
    cancel.click().await.unwrap();
    world
        .client()
        .execute_versioned("window.fetch=window.__bddFetch", vec![])
        .await
        .unwrap();
}

#[then("the category remains saved after cancelling the failed delete")]
async fn not_deleted(world: &mut CatalogWebWorld) {
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), &world.category_name).await;
}

#[when("another session removes the category before I confirm its deletion")]
async fn stale_delete(world: &mut CatalogWebWorld) {
    api(
        world,
        "DELETE",
        &format!("/api/v1/categories/{}", world.saved_id),
        json!(null),
    )
    .await;
    click(world.client(), "Delete record").await;
    confirm_delete(world).await;
}

#[then(
    "the stale delete reports not found and reload shows the missing record"
)]
async fn stale_visible(world: &mut CatalogWebWorld) {
    let error = element(
        world.client(),
        Locator::Css("[role='alertdialog'] [role='alert']"),
    )
    .await;
    assert!(
        error
            .text()
            .await
            .unwrap()
            .to_lowercase()
            .contains("couldn't find this record")
    );
    element(
        world.client(),
        Locator::XPath(
            "//*[@role='alertdialog']//button[normalize-space(.)='Cancel']",
        ),
    )
    .await
    .click()
    .await
    .unwrap();
    world.client().refresh().await.unwrap();
    missing(world).await;
}
