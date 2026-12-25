use super::support::*;
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;
use std::time::{Duration, Instant};

fn check_resource(resource: &str) {
    assert!(matches!(
        resource,
        "brands" | "tags" | "warehouses" | "customers"
    ));
}

#[given(expr = "the app is open on resource {string}")]
async fn open(world: &mut CatalogWebWorld, resource: String) {
    check_resource(&resource);
    open_browser(world, &format!("/{resource}")).await;
}

#[when(expr = "I create a {string} record through its form")]
async fn create(world: &mut CatalogWebWorld, resource: String) {
    check_resource(&resource);
    go(world, &format!("/{resource}/new")).await;
    if resource == "customers" {
        fill(
            world.client(),
            "email",
            &format!("{}@example.test", world.token),
        )
        .await;
        fill(world.client(), "full_name", &world.name(&resource)).await;
    } else {
        fill(world.client(), "name", &world.name(&resource)).await;
        if resource == "warehouses" {
            fill(world.client(), "code", &format!("BDD-{}", world.token)).await;
        }
    }
    submit(world.client()).await;
    world.saved_id = detail_id(world, &resource).await;
}

#[then(expr = "the {string} detail displays the saved name")]
async fn saved(world: &mut CatalogWebWorld, resource: String) {
    wait_for_text(world.client(), &world.name(&resource)).await;
}

#[when(expr = "I edit the {string} record name")]
async fn edit(world: &mut CatalogWebWorld, resource: String) {
    click(world.client(), "Edit").await;
    fill(
        world.client(),
        if resource == "customers" { "full_name" } else { "name" },
        &world.name(&format!("{resource}-edited")),
    )
    .await;
    submit(world.client()).await;
    wait_for_text(world.client(), &world.name(&format!("{resource}-edited")))
        .await;
}

#[then(expr = "the {string} detail keeps the edited name after reload")]
async fn reloaded(world: &mut CatalogWebWorld, resource: String) {
    go(world, &format!("/{resource}/{}", world.saved_id)).await;
    wait_for_text(world.client(), &world.name(&format!("{resource}-edited")))
        .await;
}

#[when(expr = "I delete that {string} record with confirmation")]
async fn delete(world: &mut CatalogWebWorld, _resource: String) {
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

#[then(expr = "its {string} list no longer contains the record")]
async fn absent(world: &mut CatalogWebWorld, resource: String) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if world.client().current_url().await.unwrap().path()
            == format!("/{resource}")
        {
            let text = element(world.client(), Locator::Css("main"))
                .await
                .text()
                .await
                .unwrap();
            if !text.contains(&world.name(&format!("{resource}-edited"))) {
                return;
            }
        }
        assert!(Instant::now() < deadline, "deleted record still visible");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[then(expr = "the {string} edit route survives Back Forward and reload")]
async fn history(world: &mut CatalogWebWorld, resource: String) {
    click(world.client(), "Edit").await;
    let field = if resource == "customers" { "full_name" } else { "name" };
    let selector = format!("[data-testid='field-{field}']");
    element(world.client(), Locator::Css(&selector)).await;
    world.client().back().await.unwrap();
    wait_for_text(world.client(), &world.name(&resource)).await;
    assert_eq!(detail_id(world, &resource).await, world.saved_id);
    world.client().forward().await.unwrap();
    element(world.client(), Locator::Css(&selector)).await;
    world.client().refresh().await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let value = element(world.client(), Locator::Css(&selector))
            .await
            .prop("value")
            .await
            .unwrap();
        if value.as_deref() == Some(world.name(&resource).as_str()) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "edit data not restored after reload"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    go(world, &format!("/{resource}/{}", world.saved_id)).await;
    wait_for_text(world.client(), &world.name(&resource)).await;
}

#[when(expr = "I submit a duplicate {string} record")]
async fn duplicate(world: &mut CatalogWebWorld, resource: String) {
    go(world, &format!("/{resource}/new")).await;
    if resource == "customers" {
        fill(
            world.client(),
            "email",
            &format!("{}@example.test", world.token),
        )
        .await;
        fill(world.client(), "full_name", &world.name(&resource)).await;
    } else {
        fill(world.client(), "name", &world.name(&resource)).await;
        if resource == "warehouses" {
            fill(world.client(), "code", &format!("BDD-{}", world.token)).await;
        }
    }
    submit(world.client()).await;
}

#[then(
    expr = "the {string} duplicate error preserves input and permits correction"
)]
async fn duplicate_recovery(world: &mut CatalogWebWorld, resource: String) {
    let alert =
        element(world.client(), Locator::Css("main [role='alert']")).await;
    assert!(!alert.text().await.unwrap().is_empty());
    assert_eq!(
        world.client().current_url().await.unwrap().path(),
        format!("/{resource}/new")
    );
    let field = if resource == "customers" { "full_name" } else { "name" };
    assert_eq!(
        element(
            world.client(),
            Locator::Css(&format!("[data-testid='field-{field}']"))
        )
        .await
        .prop("value")
        .await
        .unwrap()
        .unwrap(),
        world.name(&resource)
    );
    fill(world.client(), field, &world.name("corrected")).await;
    if resource == "customers" {
        fill(
            world.client(),
            "email",
            &format!("corrected-{}@example.test", world.token),
        )
        .await;
    } else if resource == "warehouses" {
        fill(world.client(), "code", &format!("FIX-{}", world.token)).await;
    }
    submit(world.client()).await;
    let corrected_id = detail_id(world, &resource).await;
    assert_ne!(corrected_id, world.saved_id);
    wait_for_text(world.client(), &world.name("corrected")).await;
    go(world, &format!("/{resource}/{}", world.saved_id)).await;
    wait_for_text(world.client(), &world.name(&resource)).await;
}
