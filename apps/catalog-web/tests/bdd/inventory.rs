use super::support::*;
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;
use serde_json::json;
use std::time::{Duration, Instant};

const FIRST_INVENTORY_PRODUCT_VALUE: &str = r#"
  const [panel, column] = arguments;
  return document.querySelector(
    `[data-inventory=${panel}] tbody tr`
  )?.cells[column]?.textContent.trim() || ''
"#;

async fn set_input(world: &CatalogWebWorld, label: &str, value: &str) {
    let input = element(
        world.client(),
        Locator::XPath(&format!(
            "//main//label[starts-with(normalize-space(.),'{label}')]//input"
        )),
    )
    .await;
    replace_input(&input, value).await;
}

async fn preview_quantity(
    world: &CatalogWebWorld,
    field: &str,
    expected: &str,
) {
    let selector = format!("[data-testid='inventory-preview-{field}']");
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(node) = world.client().find(Locator::Css(&selector)).await {
            if node.text().await.unwrap() == expected {
                return;
            }
        }
        assert!(
            Instant::now() < deadline,
            "preview {field} did not become {expected}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[when("I preview an adjustment of three units for the selected product")]
async fn preview_adjustment(world: &mut CatalogWebWorld) {
    go(world, "/inventory").await;
    choose(world.client(), "Warehouses", &world.name("warehouse")).await;
    choose(world.client(), "Products", &world.name("order-product")).await;
    preview_quantity(world, "current", "10").await;
    set_input(world, "Delta", "3").await;
}

#[then("the stock preview shows ten plus three equals thirteen without saving")]
async fn preview_unsaved(world: &mut CatalogWebWorld) {
    preview_quantity(world, "change", "+3").await;
    preview_quantity(world, "projected", "13").await;
    let product = element(
        world.client(),
        Locator::Css("[data-testid='inventory-preview-product']"),
    )
    .await;
    assert_eq!(product.text().await.unwrap(), world.name("order-product"));
    let stock = api(
        world,
        "GET",
        &format!(
            "/api/v1/warehouses/{}/inventory?product_id={}",
            world.fixtures.warehouse, world.fixtures.product
        ),
        json!(null),
    )
    .await;
    assert_eq!(stock["total_quantity"], 10);
}

#[when("I preview removing eleven units")]
async fn preview_overdraw(world: &mut CatalogWebWorld) {
    set_input(world, "Delta", "-11").await;
}

#[then("the stock preview warns that the expected stock is negative")]
async fn preview_negative(world: &mut CatalogWebWorld) {
    preview_quantity(world, "current", "10").await;
    preview_quantity(world, "projected", "-1").await;
    wait_for_text(world.client(), "This adjustment would make stock negative.")
        .await;
}

#[when("I submit an adjustment removing four units")]
async fn preview_save(world: &mut CatalogWebWorld) {
    set_input(world, "Delta", "-4").await;
    preview_quantity(world, "projected", "6").await;
    submit(world.client()).await;
}

#[then("the stock preview refreshes to six units after saving")]
async fn preview_saved(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), "Stock adjustment saved.").await;
    preview_quantity(world, "current", "6").await;
    preview_quantity(world, "projected", "6").await;
    if let Ok(directory) = std::env::var("CATALOG_BDD_ARTIFACT_DIR") {
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(
            std::path::Path::new(&directory)
                .join("inventory-stock-preview.png"),
            world.client().screenshot().await.unwrap(),
        )
        .unwrap();
    }
}

#[when("I select a warehouse where the product has no stock")]
async fn preview_empty_warehouse(world: &mut CatalogWebWorld) {
    api(
        world,
        "POST",
        "/api/v1/warehouses",
        json!({
            "name": world.name("empty-warehouse"),
            "code": format!("EMPTY-{}", world.token),
            "status": "active",
        }),
    )
    .await;
    choose(world.client(), "Warehouses", &world.name("empty-warehouse")).await;
}

#[then("the stock preview shows zero units for that warehouse")]
async fn preview_empty(world: &mut CatalogWebWorld) {
    preview_quantity(world, "current", "0").await;
    preview_quantity(world, "projected", "0").await;
}

async fn quantity(world: &CatalogWebWorld, expected: i64) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let row_xpath = format!(
            r#"//table[.//th[normalize-space(.)='Quantity']]
               //tbody/tr[td[1][normalize-space(.)='#{}']]"#,
            world.fixtures.product
        );
        if let Ok(row) = world.client().find(Locator::XPath(&row_xpath)).await {
            let cells = row.find_all(Locator::Css("td")).await.unwrap();
            if cells[1].text().await.unwrap() == expected.to_string() {
                return;
            }
        }
        assert!(Instant::now() < deadline, "stock did not become {expected}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[when("a temporary network failure interrupts my adjustment of three units")]
async fn interrupted(world: &mut CatalogWebWorld) {
    go(world, "/inventory").await;
    choose(world.client(), "Warehouses", &world.name("warehouse")).await;
    choose(world.client(), "Products", &world.name("order-product")).await;
    click(world.client(), "Load balances & movements").await;
    quantity(world, 10).await;
    set_input(world, "Delta", "3").await;
    set_input(world, "Idempotency key", &world.name("adjustment")).await;
    world.client().execute_versioned(r#"
      const original=window.fetch;
      let fail=true;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        const method=options?.method||input.method||'GET';
        if(fail && method.toUpperCase()==='POST' && url.pathname.endsWith('/inventory-adjustments')){
          fail=false;return Promise.reject(new TypeError('BDD temporary network failure'));
        }
        return original(input,options);
      };
    "#,vec![]).await.unwrap();
    submit(world.client()).await;
}

#[then("the inventory form keeps the delta and key and stock remains ten")]
async fn retained(world: &mut CatalogWebWorld) {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let text = element(world.client(), Locator::Css("main"))
            .await
            .text()
            .await
            .unwrap();
        if text.contains("BDD temporary network failure") {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "network failure was not displayed"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    for (label, value) in [
        ("Delta", "3".to_owned()),
        ("Idempotency key", world.name("adjustment")),
    ] {
        assert_eq!(
            element(
                world.client(),
                Locator::XPath(&format!(
                    "//main//label[starts-with(normalize-space(.),'{label}')]//input"
                ))
            )
            .await
            .prop("value")
            .await
            .unwrap()
            .unwrap(),
            value
        );
    }
    quantity(world, 10).await;
}

#[when("I retry the unchanged adjustment through the form")]
async fn retry(world: &mut CatalogWebWorld) {
    submit(world.client()).await;
}

#[then("stock is thirteen and the adjustment is recorded once")]
async fn recorded(world: &mut CatalogWebWorld) {
    let delta = element(
        world.client(),
        Locator::XPath(
            "//main//label[starts-with(normalize-space(.),'Delta')]//input",
        ),
    )
    .await;
    let deadline = Instant::now() + Duration::from_secs(20);
    while delta.prop("value").await.unwrap().unwrap() != "" {
        assert!(
            Instant::now() < deadline,
            "adjustment did not finish successfully"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    quantity(world, 13).await;
    let movements = api(
        world,
        "GET",
        &format!(
            "/api/v1/warehouses/{}/movements?per_page=100",
            world.fixtures.warehouse
        ),
        json!(null),
    )
    .await;
    let count = movements["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["idempotency_key"] == world.name("adjustment"))
        .count();
    assert_eq!(count, 1, "retry/replay must not duplicate the ledger entry");
}

#[when("I replay the same delta and idempotency key through the form")]
async fn replay(world: &mut CatalogWebWorld) {
    set_input(world, "Delta", "3").await;
    set_input(world, "Idempotency key", &world.name("adjustment")).await;
    submit(world.client()).await;
}

#[given(
    "a warehouse with controlled pages of 121 balances and movements is open"
)]
async fn paged_inventory(world: &mut CatalogWebWorld) {
    open_browser(world, "/inventory").await;
    super::fixtures::order(world).await;
    go(world, "/inventory").await;
    choose(world.client(), "Warehouses", &world.name("warehouse")).await;
    world.client().execute_versioned(r#"
      const [warehouse] = arguments;
      const original = window.fetch;
      window.__balanceQuantity = 2;
      window.fetch = (input, options) => {
        const url = new URL(typeof input === 'string' ? input : input.url, location.href);
        const prefix = '/api/v1/warehouses/' + warehouse;
        const balance = url.pathname === prefix + '/inventory';
        const movement = url.pathname === prefix + '/movements';
        if (!balance && !movement) return original(input, options);
        const page = Number(url.searchParams.get('page') || 1);
        const per_page = Number(url.searchParams.get('per_page') || 20);
        let ids = Array.from({length:121}, (_,i) => i+1);
        if (movement && url.searchParams.get('newest_first') === 'true') ids.reverse();
        const data = ids.slice((page-1)*per_page,page*per_page).map(id => balance
          ? {warehouse_id:warehouse,product_id:id,quantity:window.__balanceQuantity,updated_at:'2026-11-06T00:00:00Z'}
          : {id,warehouse_id:warehouse,product_id:id,order_id:null,kind:'adjustment',delta:2,created_at:'2026-11-06T00:00:00Z'});
        return Promise.resolve(new Response(JSON.stringify({data,pagination:{page,per_page,total:121},
          ...(balance ? {total_quantity:121*window.__balanceQuantity} : {})}),{headers:{'Content-Type':'application/json'}}));
      };
    "#, vec![json!(world.fixtures.warehouse)]).await.unwrap();
    click(world.client(), "Load balances & movements").await;
}

async fn first_inventory_product(
    world: &CatalogWebWorld,
    panel: &str,
    expected: &str,
) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        // Read the row atomically while reactive updates may replace its cells.
        let column = if panel == "balances" { 0 } else { 1 };
        let value = world
            .client()
            .execute_versioned(
                FIRST_INVENTORY_PRODUCT_VALUE,
                vec![json!(panel), json!(column)],
            )
            .await
            .unwrap();
        if value == json!(expected) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{panel} did not reach first product {expected}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[then(
    "Inventory shows warehouse totals and the newest movement across all pages"
)]
async fn paged_totals(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), "242").await;
    first_inventory_product(world, "balances", "#1").await;
    first_inventory_product(world, "movements", "#121").await;
    for panel in ["balances", "movements"] {
        assert_eq!(
            world
                .client()
                .find_all(Locator::Css(&format!(
                    "[data-inventory={panel}] tbody tr"
                )))
                .await
                .unwrap()
                .len(),
            20
        );
        let text = element(
            world.client(),
            Locator::Css(&format!("[data-inventory={panel}] nav")),
        )
        .await
        .text()
        .await
        .unwrap();
        assert!(
            text.replace(['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'], "")
                .contains("20 / 121"),
            "{text}"
        );
    }
}

#[when(
    "I page both inventory panels forward and back and refresh the same balance IDs"
)]
async fn page_and_refresh(world: &mut CatalogWebWorld) {
    for (panel, expected) in [("balances", "#21"), ("movements", "#101")] {
        element(
            world.client(),
            Locator::XPath(&format!(
                "//*[@data-inventory='{panel}']//nav//button[contains(.,'Next')]"
            )),
        )
        .await
        .click()
        .await
        .unwrap();
        first_inventory_product(world, panel, expected).await;
    }
    for (panel, expected) in [("balances", "#1"), ("movements", "#121")] {
        element(
            world.client(),
            Locator::XPath(&format!(
                "//*[@data-inventory='{panel}']//nav//button[contains(.,'Previous')]"
            )),
        )
        .await
        .click()
        .await
        .unwrap();
        first_inventory_product(world, panel, expected).await;
    }
    world
        .client()
        .execute_versioned("window.__balanceQuantity=7", vec![])
        .await
        .unwrap();
    click(world.client(), "Load balances & movements").await;
}

#[then("Inventory keeps the warehouse total and updates existing keyed rows")]
async fn refreshed_page(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), "847").await;
    first_inventory_product(world, "balances", "#1").await;
    let cells = element(
        world.client(),
        Locator::Css("[data-inventory=balances] tbody tr"),
    )
    .await
    .find_all(Locator::Css("td"))
    .await
    .unwrap();
    assert_eq!(cells[1].text().await.unwrap(), "7");
}
