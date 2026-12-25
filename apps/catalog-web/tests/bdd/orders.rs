use super::{fixtures, support::*};
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;
use serde_json::json;

const ORDER_ACTIONS_ARE_HIDDEN: &str = "//main//button[normalize-space(.)='Confirm order' or normalize-space(.)='Cancel order']";
const ORDER_QUANTITY_EDITORS_ARE_HIDDEN: &str = "[data-testid='order-item-quantity-display'], [data-testid='order-item-quantity'] input";
const PRODUCT_LOOKUP_USES_PAGED_RESULTS: &str = r#"
  return performance.getEntriesByType('resource').some(entry =>
    entry.name.includes('/lookups/products?')
    && entry.name.includes('per_page=20')
  )
"#;

#[given(
    "an isolated customer address product and warehouse with ten units exist"
)]
async fn setup(world: &mut CatalogWebWorld) {
    open_browser(world, "/orders").await;
    fixtures::order(world).await;
}

#[when("I create a draft order for two units through the form")]
async fn create(world: &mut CatalogWebWorld) {
    click(world.client(), "Create draft order").await;
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(20);
    while world.client().current_url().await.unwrap().path() != "/orders/new" {
        assert!(
            std::time::Instant::now() < deadline,
            "Create draft order did not open the new-order form"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    choose(world.client(), "Customer", &world.name("customer")).await;
    choose(world.client(), "Delivery address", &world.name("street")).await;
    choose(world.client(), "Warehouses", &world.name("warehouse")).await;
    choose(world.client(), "Products", &world.name("order-product")).await;
    let quantity = element(
        world.client(),
        Locator::XPath(
            "//label[starts-with(normalize-space(.),'Quantity')]//input",
        ),
    )
    .await;
    replace_input(&quantity, "2").await;
    submit(world.client()).await;
    world.saved_id = detail_id(world, "orders").await;
}

#[then("the draft detail shows the customer address product and total")]
async fn draft(world: &mut CatalogWebWorld) {
    for text in [
        world.name("customer"),
        world.name("street"),
        world.name("order-product"),
        "250,000".into(),
        "This order is a draft.".into(),
    ] {
        wait_for_text(world.client(), &text).await;
    }
}

async fn edit_quantity(world: &CatalogWebWorld, index: usize, value: &str) {
    let input = element(
        world.client(),
        Locator::XPath(&format!(
            "(//*[@data-testid='order-edit-row']//input[@inputmode='numeric'])[{}]",
            index + 1
        )),
    )
    .await;
    replace_input(&input, value).await;
}

async fn save_items(world: &CatalogWebWorld) {
    click(world.client(), "Save all").await;
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !world
        .client()
        .find_all(Locator::Css("[data-testid='order-items-editor']"))
        .await
        .unwrap()
        .is_empty()
    {
        assert!(
            std::time::Instant::now() < deadline,
            "editor did not close after save"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

#[when("I add another product and edit quantities in the draft")]
async fn add_items(world: &mut CatalogWebWorld) {
    fixtures::product(
        world,
        "extra-product",
        world.fixtures.category,
        "active",
    )
    .await;
    click(world.client(), "Edit order").await;
    world
        .client()
        .set_window_rect(0, 0, 390, 844)
        .await
        .unwrap();
    let overflow = world
        .client()
        .execute_versioned(
            "return document.documentElement.scrollWidth > window.innerWidth",
            vec![],
        )
        .await
        .unwrap();
    assert_eq!(overflow, false, "order editor must fit a mobile viewport");
    world
        .client()
        .set_window_rect(0, 0, 1440, 1000)
        .await
        .unwrap();
    edit_quantity(world, 0, "4").await;
    element(
        world.client(),
        Locator::Css("button[aria-controls='order-edit-speed-dial-actions']"),
    )
    .await
    .click()
    .await
    .unwrap();
    element(
        world.client(),
        Locator::XPath(
            "//*[@id='order-edit-speed-dial-actions']//button[normalize-space(.)='Add product']",
        ),
    )
    .await
    .click()
    .await
    .unwrap();
    // The newest picker is the only empty Products combobox.
    let pickers = world
        .client()
        .find_all(Locator::Css(
            "[data-testid='order-items-editor'] [role='combobox']",
        ))
        .await
        .unwrap();
    let picker = pickers.last().unwrap();
    picker.click().await.unwrap();
    picker
        .send_keys(&world.name("order-product"))
        .await
        .unwrap();
    wait_for_text(world.client(), "No matching records found").await;
    assert!(
        world
            .client()
            .find_all(Locator::XPath(&format!(
                "//*[@role='option'][contains(normalize-space(.),'{}')]",
                world.name("order-product")
            )))
            .await
            .unwrap()
            .is_empty(),
        "existing products must be excluded from another row"
    );
    replace_input(&picker, &world.name("extra-product")).await;
    choose_open_option(world.client(), &world.name("extra-product")).await;
    let bounded_lookup = world
        .client()
        .execute_versioned(PRODUCT_LOOKUP_USES_PAGED_RESULTS, vec![])
        .await
        .unwrap();
    assert_eq!(
        bounded_lookup, true,
        "product choices must use paged AJAX lookups"
    );
    edit_quantity(world, 1, "3").await;
    save_items(world).await;
}

#[then("the saved draft contains both products with the recalculated total")]
async fn added_items(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), "875,000").await;
    let order = api(
        world,
        "GET",
        &format!("/api/v1/orders/{}", world.saved_id),
        json!(null),
    )
    .await;
    assert_eq!(order["items"].as_array().unwrap().len(), 2);
    assert_eq!(order["total_vnd"], 875000);
}

#[when("I remove a product and replace the remaining product in the draft")]
async fn replace_items(world: &mut CatalogWebWorld) {
    click(world.client(), "Edit order").await;
    element(
        world.client(),
        Locator::XPath(
            "(//*[@data-testid='order-items-editor']//button[normalize-space(.)='Remove'])[1]",
        ),
    )
    .await
    .click()
    .await
    .unwrap();
    choose(world.client(), "Products", &world.name("order-product")).await;
    edit_quantity(world, 0, "0").await;
    click(world.client(), "Save all").await;
    wait_for_text(world.client(), "Enter a whole number from 1 to 10,000.")
        .await;
    edit_quantity(world, 0, "3").await;
    save_items(world).await;
}

#[then(
    "the saved draft keeps the edited products after reload without changing stock"
)]
async fn edited_items(world: &mut CatalogWebWorld) {
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), "375,000").await;
    let order = api(
        world,
        "GET",
        &format!("/api/v1/orders/{}", world.saved_id),
        json!(null),
    )
    .await;
    assert_eq!(order["items"].as_array().unwrap().len(), 1);
    assert_eq!(order["items"][0]["product_id"], world.fixtures.product);
    assert_eq!(order["items"][0]["quantity"], 3);
    let balances = api(
        world,
        "GET",
        &format!("/api/v1/warehouses/{}/inventory", world.fixtures.warehouse),
        json!(null),
    )
    .await;
    assert_eq!(balances["data"][0]["quantity"], 10);
}

#[when("I edit the quantity directly in the order item table")]
async fn inline_quantity(world: &mut CatalogWebWorld) {
    for heading in ["Quantity", "Unit price", "Subtotal"] {
        element(
            world.client(),
            Locator::XPath(&format!(
                "//main//th[normalize-space(.)='{heading}']"
            )),
        )
        .await;
    }
    assert!(
        world
            .client()
            .find_all(Locator::Css("[data-testid='order-item-quantity'] input"))
            .await
            .unwrap()
            .is_empty()
    );
    open_inline_quantity(world).await;
    element(
        world.client(),
        Locator::XPath("//main//th[normalize-space(.)='Actions']"),
    )
    .await;
    let input = element(
        world.client(),
        Locator::Css("[data-testid='order-item-quantity'] input"),
    )
    .await;
    // The row's reactive effect focuses the new input after it is mounted.
    element(
        world.client(),
        Locator::Css("[data-testid='order-item-quantity'] input:focus"),
    )
    .await;
    replace_input(&input, "5").await;
    input.send_keys("\u{e00c}").await.unwrap();
    assert_eq!(
        element(
            world.client(),
            Locator::Css("[data-testid='order-item-quantity-display']")
        )
        .await
        .text()
        .await
        .unwrap(),
        "3"
    );
    open_inline_quantity(world).await;
    let input = element(
        world.client(),
        Locator::Css("[data-testid='order-item-quantity'] input"),
    )
    .await;
    replace_input(&input, "0").await;
    click(world.client(), "Save changes").await;
    wait_for_text(world.client(), "Enter a whole number from 1 to 10,000.")
        .await;
    replace_input(&input, "4").await;
    wait_for_text(world.client(), "500,000").await;
    let order = api(
        world,
        "GET",
        &format!("/api/v1/orders/{}", world.saved_id),
        json!(null),
    )
    .await;
    assert_eq!(
        order["total_vnd"], 375000,
        "preview must not save prematurely"
    );
}

async fn open_inline_quantity(world: &CatalogWebWorld) {
    // The current quantity control opens on a single click. A second pointer
    // click can steal focus after the row swaps the button for its input.
    element(
        world.client(),
        Locator::Css("[data-testid='order-item-quantity-display']"),
    )
    .await
    .click()
    .await
    .unwrap();
}

#[then(
    "the line subtotal previews the new quantity and saves after confirmation"
)]
async fn saved_inline_quantity(world: &mut CatalogWebWorld) {
    click(world.client(), "Save changes").await;
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        let order = api(
            world,
            "GET",
            &format!("/api/v1/orders/{}", world.saved_id),
            json!(null),
        )
        .await;
        if order["total_vnd"] == 500000 {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "inline quantity was not saved"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), "500,000").await;
    let label = element(
        world.client(),
        Locator::Css("[data-testid='order-item-quantity-display']"),
    )
    .await;
    assert_eq!(label.text().await.unwrap(), "4");
    assert!(
        world
            .client()
            .find_all(Locator::Css("[data-testid='order-item-quantity'] input"))
            .await
            .unwrap()
            .is_empty()
    );
    if let Ok(directory) = std::env::var("CATALOG_BDD_ARTIFACT_DIR") {
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            std::path::Path::new(&directory).join("order-items-desktop.png"),
            world.client().screenshot().await.unwrap(),
        )
        .unwrap();
        world
            .client()
            .set_window_rect(0, 0, 390, 844)
            .await
            .unwrap();
        let overflow = world
            .client()
            .execute_versioned(
                "return document.documentElement.scrollWidth > window.innerWidth",
                vec![],
            )
            .await
            .unwrap();
        assert_eq!(
            overflow, false,
            "item table should scroll inside its container on mobile"
        );
        std::fs::write(
            std::path::Path::new(&directory).join("order-items-mobile.png"),
            world.client().screenshot().await.unwrap(),
        )
        .unwrap();
        world
            .client()
            .set_window_rect(0, 0, 1440, 1000)
            .await
            .unwrap();
    }
}

async fn transition(world: &CatalogWebWorld, label: &str) {
    go(world, &format!("/orders/{}", world.saved_id)).await;
    click(world.client(), label).await;
    let confirmation = if label == "Confirm order" { "Confirm" } else { label };
    element(
        world.client(),
        Locator::XPath(&format!(
            "//*[@role='alertdialog']//button[normalize-space(.)='{confirmation}']"
        )),
    )
    .await
    .click()
    .await
    .unwrap();
}

#[when("I confirm the order through its confirmation dialog")]
async fn confirm(world: &mut CatalogWebWorld) {
    transition(world, "Confirm order").await;
    wait_for_text(world.client(), "Stock has been deducted.").await;
}

async fn inventory(world: &CatalogWebWorld, quantity: i64, movement: &str) {
    go(world, "/inventory").await;
    choose(world.client(), "Warehouses", &world.name("warehouse")).await;
    click(world.client(), "Load balances & movements").await;
    let row_xpath = format!(
        "//table[.//th[normalize-space(.)='Quantity']]//tbody/tr[td[1][normalize-space(.)='#{}']]",
        world.fixtures.product
    );
    let row = Locator::XPath(&row_xpath);
    // Wait for actual loaded data rather than accepting the previous warehouse's rows.
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(15);
    let expected_quantity = quantity.to_string();
    loop {
        let current_quantity = async {
            let row = world.client().find(row).await.ok()?;
            let cells = row.find_all(Locator::Css("td")).await.ok()?;
            if cells.len() < 2 {
                return None;
            }
            cells[1].text().await.ok()
        }
        .await;
        if current_quantity.as_deref() == Some(expected_quantity.as_str()) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "inventory quantity did not become {quantity}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    wait_for_text(world.client(), movement).await;
}

#[then("inventory shows eight units and a confirmation movement")]
async fn deducted(world: &mut CatalogWebWorld) {
    inventory(world, 8, "Order confirmed").await;
}

#[when("I cancel the confirmed order through its confirmation dialog")]
async fn cancel(world: &mut CatalogWebWorld) {
    transition(world, "Cancel order").await;
    wait_for_text(world.client(), "This order is cancelled").await;
}

#[then("inventory shows ten units and a cancellation movement")]
async fn restored(world: &mut CatalogWebWorld) {
    inventory(world, 10, "Order cancelled").await;
}

#[then("the reloaded order is cancelled and cannot be confirmed again")]
async fn cancelled(world: &mut CatalogWebWorld) {
    go(world, &format!("/orders/{}", world.saved_id)).await;
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), "This order is cancelled").await;
    assert!(
        world
            .client()
            .find_all(Locator::XPath(ORDER_ACTIONS_ARE_HIDDEN))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        world
            .client()
            .find_all(Locator::Css(ORDER_QUANTITY_EDITORS_ARE_HIDDEN))
            .await
            .unwrap()
            .is_empty()
    );
}

#[given(
    "121 isolated orders exist with the oldest order owned by a distinct customer"
)]
async fn many_orders(world: &mut CatalogWebWorld) {
    open_browser(world, "/orders").await;
    fixtures::order(world).await;
    let other = api(
        world,
        "POST",
        "/api/v1/customers",
        json!({
            "email": format!("other-{}@example.test", world.token),
            "full_name": world.name("other-buyer"),
            "status": "active",
        }),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    let address = api(
        world,
        "POST",
        &format!("/api/v1/customers/{other}/addresses"),
        json!({
            "recipient_name": "Other buyer",
            "phone": "0901234567",
            "address_line": "Other street",
            "city": "Da Nang",
        }),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    for index in 0..121 {
        let (customer, delivery) = if index == 0 {
            (world.fixtures.customer, world.fixtures.address)
        } else {
            (other, address)
        };
        let order = api(
            world,
            "POST",
            "/api/v1/orders",
            json!({
                "customer_id": customer,
                "warehouse_id": world.fixtures.warehouse,
                "address_id": delivery,
                "items": [{
                    "product_id": world.fixtures.product,
                    "quantity": 1,
                }],
            }),
        )
        .await;
        if index == 0 {
            world.saved_id = order["id"].as_i64().unwrap();
        }
    }
    go(world, &format!("/orders?q={}", world.token)).await;
    wait_for_text(world.client(), "Showing 24 / 121 records").await;
    let headings = element(world.client(), Locator::Css("main"))
        .await
        .text()
        .await
        .unwrap();
    assert!(!headings.lines().any(|line| {
        line.replace(['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], "")
            == format!("Order #{}", world.saved_id)
    }));
}

#[when("I move between filtered order pages with browser history")]
async fn paging_history(world: &mut CatalogWebWorld) {
    let first = world
        .client()
        .find_all(Locator::Css("main article h2"))
        .await
        .unwrap();
    let mut names = Vec::new();
    for heading in first {
        names.push(heading.text().await.unwrap());
    }
    click(world.client(), "Next").await;
    wait_for_text(world.client(), "Page 2 of 6").await;
    // URL/page state changes before the response. Read the new cards after refreshing ends.
    element(
        world.client(),
        Locator::Css("main article:not(.animate-pulse) h2"),
    )
    .await;
    let second = world
        .client()
        .find_all(Locator::Css("main article h2"))
        .await
        .unwrap();
    assert_eq!(second.len(), 24);
    for heading in second {
        assert!(!names.contains(&heading.text().await.unwrap()));
    }
    world.client().back().await.unwrap();
    wait_for_text(world.client(), "Page 1 of 6").await;
    world.client().forward().await.unwrap();
    wait_for_text(world.client(), "Page 2 of 6").await;
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), "Page 2 of 6").await;
    assert!(
        world
            .client()
            .current_url()
            .await
            .unwrap()
            .query()
            .unwrap()
            .contains(&world.token)
    );
}

#[then("order search finds the oldest order and resets the page after reload")]
async fn find_oldest(world: &mut CatalogWebWorld) {
    let input = element(
        world.client(),
        Locator::Css("main input[type='search']:not([role='combobox'])"),
    )
    .await;
    replace_input(&input, &world.name("customer")).await;
    wait_for_text(world.client(), "Showing 1 / 1 record").await;
    wait_for_text(world.client(), &format!("Order #{}", world.saved_id)).await;
    wait_for_text(world.client(), "Page 1 of 1").await;
    world.client().refresh().await.unwrap();
    wait_for_text(world.client(), "Showing 1 / 1 record").await;
    wait_for_text(world.client(), &format!("Order #{}", world.saved_id)).await;
}
