use super::super::CatalogWebWorld;
use super::support::*;
use cucumber::{then, when};
use fantoccini::Locator;
use std::time::Duration;

#[when("I dismiss the category delete dialog with Escape")]
async fn dismiss_delete(world: &mut CatalogWebWorld) {
    click(world.client(), "Delete record").await;
    element(world.client(), Locator::Css("[role='alertdialog']")).await;
    assert_eq!(
        world
            .client()
            .execute_versioned(
                "return !!document.activeElement.closest('[role=alertdialog]')",
                vec![]
            )
            .await
            .unwrap(),
        serde_json::json!(true)
    );
    // Tab stays in the dialog; Escape cancels without saving/deleting anything.
    world
        .client()
        .active_element()
        .await
        .unwrap()
        .send_keys("\u{e004}")
        .await
        .unwrap();
    assert_eq!(
        world
            .client()
            .execute_versioned(
                "return !!document.activeElement.closest('[role=alertdialog]')",
                vec![]
            )
            .await
            .unwrap(),
        serde_json::json!(true)
    );
    world
        .client()
        .active_element()
        .await
        .unwrap()
        .send_keys("\u{e00c}")
        .await
        .unwrap();
}

#[then("the category remains saved after reload")]
async fn retained_after_cancel(world: &mut CatalogWebWorld) {
    assert!(
        world
            .client()
            .find_all(Locator::Css("[role='alertdialog']"))
            .await
            .unwrap()
            .is_empty()
    );
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let focus = world
            .client()
            .execute_versioned(
                "return document.activeElement.textContent.trim()",
                vec![],
            )
            .await
            .unwrap();
        if focus == serde_json::json!("Delete record") {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "dialog did not restore focus to its trigger: {focus}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), &world.updated_category_name).await;
}

#[when("I create a category through the form")]
async fn create_category(world: &mut CatalogWebWorld) {
    let client = world.client.as_ref().expect("browser was opened");
    client
        .find(Locator::XPath(
            "//button[normalize-space(.)='Add category']",
        ))
        .await
        .expect("find Add category action")
        .click()
        .await
        .expect("open create category form");

    client
        .find(Locator::Css("[data-testid='field-name']"))
        .await
        .expect("find category name field")
        .send_keys(&world.category_name)
        .await
        .expect("enter unique category name");
    client
        .find(Locator::Css("button[type='submit']"))
        .await
        .expect("find category submit button")
        .click()
        .await
        .expect("submit category form");
}

#[then("the saved category detail displays its name")]
async fn saved_category_is_displayed(world: &mut CatalogWebWorld) {
    let client = world.client.as_ref().expect("browser was opened");
    wait_for_text(client, &world.category_name).await;

    let current_url = client.current_url().await.expect("read current URL");
    assert!(
        current_url.path().starts_with("/categories/"),
        "expected category detail URL, got {current_url}"
    );
    let source = client.source().await.expect("read rendered page");
    assert!(
        source.contains(&world.category_name),
        "category detail should display the created name"
    );
}

#[when("I edit the saved category name")]
async fn edit_category(world: &mut CatalogWebWorld) {
    let client = world.client.as_ref().expect("browser was opened");
    client
        .find(Locator::XPath("//button[normalize-space(.)='Edit']"))
        .await
        .expect("find category edit action")
        .click()
        .await
        .expect("open category edit form");

    let name_field = client
        .find(Locator::Css("[data-testid='field-name']"))
        .await
        .expect("find category name field");
    replace_input(&name_field, &world.updated_category_name).await;
    client
        .find(Locator::Css("button[type='submit']"))
        .await
        .expect("find category save button")
        .click()
        .await
        .expect("save category changes");
}

#[then("the updated category detail displays the new name")]
async fn updated_category_is_displayed(world: &mut CatalogWebWorld) {
    let client = world.client.as_ref().expect("browser was opened");
    wait_for_text(client, &world.updated_category_name).await;
    let current_url = client.current_url().await.expect("read current URL");
    assert!(
        current_url.path().starts_with("/categories/"),
        "expected edited category detail URL, got {current_url}"
    );
}

#[when("I delete the category with confirmation")]
async fn delete_category(world: &mut CatalogWebWorld) {
    let client = world.client.as_ref().expect("browser was opened");
    client
        .find(Locator::XPath(
            "//button[normalize-space(.)='Delete record']",
        ))
        .await
        .expect("find category delete action")
        .click()
        .await
        .expect("open delete confirmation dialog");
    client
        .find(Locator::XPath(
            "//section[@role='alertdialog']//button[normalize-space(.)='Delete record']",
        ))
        .await
        .expect("find delete confirmation action")
        .click()
        .await
        .expect("confirm category deletion");
}

#[then("the deleted category is absent from the list")]
async fn deleted_category_is_absent(world: &mut CatalogWebWorld) {
    let client = world.client.as_ref().expect("browser was opened");
    for _ in 0..50 {
        let current_url = client.current_url().await.expect("read current URL");
        let source = client.source().await.unwrap_or_default();
        if current_url.path() == "/categories"
            && !source.contains(&world.updated_category_name)
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    let current_url = client.current_url().await.expect("read current URL");
    let source = client.source().await.unwrap_or_default();
    panic!("deleted category remains visible at {current_url}: {source}");
}
