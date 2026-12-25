use super::support::*;
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;
use serde_json::json;

#[given("the Catalog Web app is open on Customers")]
async fn open(world: &mut CatalogWebWorld) {
    open_browser(world, "/customers").await;
}

#[when("I create a customer through the form")]
async fn create(world: &mut CatalogWebWorld) {
    click(world.client(), "Add customer").await;
    fill(
        world.client(),
        "email",
        &format!("{}@example.test", world.token),
    )
    .await;
    fill(world.client(), "full_name", &world.name("customer")).await;
    submit(world.client()).await;
    world.fixtures.customer = detail_id(world, "customers").await;
}

#[then("its customer detail displays the saved profile")]
async fn profile(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), &world.name("customer")).await;
    wait_for_text(world.client(), &format!("{}@example.test", world.token))
        .await;
}

#[when("I create an address under that customer")]
async fn address(world: &mut CatalogWebWorld) {
    click(world.client(), "Manage addresses").await;
    click(world.client(), "Add address").await;
    for (field, value) in [
        ("recipient_name", world.name("customer")),
        ("phone", "0901234567".into()),
        ("address_line", world.name("street")),
        ("city", "Da Nang".into()),
    ] {
        fill(world.client(), field, &value).await;
    }
    submit(world.client()).await;
    world.fixtures.address = detail_id(world, "customers").await;
}

#[then("its address detail belongs to that customer")]
async fn owner(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), &world.name("street")).await;
    let url = world.client().current_url().await.unwrap();
    assert_eq!(
        url.path(),
        format!(
            "/customers/{}/addresses/{}",
            world.fixtures.customer, world.fixtures.address
        )
    );
    let address = api(
        world,
        "GET",
        &format!(
            "/api/v1/customers/{}/addresses/{}",
            world.fixtures.customer, world.fixtures.address
        ),
        json!(null),
    )
    .await;
    assert_eq!(address["customer_id"], world.fixtures.customer);
}

#[when("I edit the address city")]
async fn edit(world: &mut CatalogWebWorld) {
    click(world.client(), "Edit").await;
    fill(world.client(), "city", "Ha Noi").await;
    submit(world.client()).await;
    wait_for_text(world.client(), "Ha Noi").await;
}

#[then("the customer address list keeps the edited address after reload")]
async fn persisted(world: &mut CatalogWebWorld) {
    go(
        world,
        &format!("/customers/{}/addresses", world.fixtures.customer),
    )
    .await;
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), &world.name("street")).await;
    wait_for_text(world.client(), "Ha Noi").await;
}

#[when("I delete the saved address with confirmation")]
async fn delete_address(world: &mut CatalogWebWorld) {
    go(
        world,
        &format!(
            "/customers/{}/addresses/{}",
            world.fixtures.customer, world.fixtures.address
        ),
    )
    .await;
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

#[then("the customer address list no longer displays that address")]
async fn address_absent(world: &mut CatalogWebWorld) {
    let expected = format!("/customers/{}/addresses", world.fixtures.customer);
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(20);
    while world.client().current_url().await.unwrap().path() != expected {
        assert!(
            std::time::Instant::now() < deadline,
            "address delete did not return to owner list"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    wait_for_text(world.client(), "No records").await;
    assert!(
        !element(world.client(), Locator::Css("main"))
            .await
            .text()
            .await
            .unwrap()
            .contains(&world.name("street"))
    );
}
