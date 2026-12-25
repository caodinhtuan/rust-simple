use super::{fixtures, support::*};
use crate::CatalogWebWorld;
use cucumber::{given, then};
use fantoccini::Locator;
use serde_json::{Value, json};
use std::{
    io::Write,
    process::{Command, Stdio},
};

async fn create(world: &mut CatalogWebWorld, items: Vec<Value>) {
    let order = api(
        world,
        "POST",
        "/api/v1/orders",
        json!({
            "customer_id": world.fixtures.customer,
            "address_id": world.fixtures.address,
            "warehouse_id": world.fixtures.warehouse,
            "items": items,
        }),
    )
    .await;
    world.saved_id = order["id"].as_i64().unwrap();
}

#[given(regex = r#"^an invoice order in "([^"]+)" status$"#)]
async fn single_order(world: &mut CatalogWebWorld, status: String) {
    open_browser(world, "/orders").await;
    fixtures::order(world).await;
    create(
        world,
        vec![json!({"product_id":world.fixtures.product,"quantity":2})],
    )
    .await;
    if status != "draft" {
        let action = if status == "confirmed" { "confirm" } else { "cancel" };
        let order = api(
            world,
            "POST",
            &format!("/api/v1/orders/{}/{action}", world.saved_id),
            json!({}),
        )
        .await;
        assert_eq!(order["status"], status);
    }
}

async fn open_modal(world: &CatalogWebWorld, selector: &str) {
    let trigger = element(world.client(), Locator::XPath(selector)).await;
    let path = world.client().current_url().await.unwrap();
    trigger.send_keys("\u{e007}").await.unwrap();
    element(
        world.client(),
        Locator::Css("dialog[open] .invoice-document"),
    )
    .await;
    assert_eq!(world.client().current_url().await.unwrap(), path);
}

#[then(
    regex = r#"^its detail and list open the same "([^"]+)" invoice without navigating$"#
)]
async fn modal_from_both(world: &mut CatalogWebWorld, status: String) {
    let detail = format!("/orders/{}", world.saved_id);
    go(world, &detail).await;
    open_modal(world, "//main//button[normalize-space(.)='View invoice']")
        .await;
    let modal = Locator::Css("dialog[open] .invoice-document");
    let on_detail = element(world.client(), modal).await.text().await.unwrap();
    assert!(on_detail.contains(&world.name("order-product")));
    assert!(on_detail.contains("250,000"));
    let status_label = match status.as_str() {
        "draft" => "Draft",
        "confirmed" => "Confirmed",
        _ => "Cancelled",
    };
    assert!(on_detail.contains(status_label));
    if status == "draft" && is_headless() {
        save_artifacts(world, "invoice", "modal-desktop").await;
        let text = capture_pdf(world, "single").await;
        if let Some(text) = text {
            assert_eq!(text.matches('\u{000c}').count(), 1);
            assert!(text.contains("250,000"));
            assert!(!text.contains("Choose Save as PDF"));
        }
    }
    let title = world.client().execute_versioned(
        "window.print = () => { window.invoicePrintTitle = document.title }; return true;",
        vec![],
    ).await.unwrap();
    assert_eq!(title, true);
    click(world.client(), "Save as PDF").await;
    assert_eq!(
        world
            .client()
            .execute_versioned("return window.invoicePrintTitle", vec![])
            .await
            .unwrap(),
        format!("order-{}-invoice", world.saved_id),
    );
    element(
        world.client(),
        Locator::Css("dialog[open] button[aria-label=Close]"),
    )
    .await
    .click()
    .await
    .unwrap();
    assert_eq!(
        world.client().execute_versioned(
            "return document.activeElement.textContent.trim() === 'View invoice' && !document.querySelector('dialog[open]')",
            vec![],
        ).await.unwrap(),
        true,
    );
    go(world, "/orders").await;
    let card =
        format!("//*[@data-testid='order-card-actions'][a[@href='{detail}']]");
    let trigger = format!("{card}/button[normalize-space(.)='View invoice']");
    let actions = element(world.client(), Locator::XPath(&card)).await;
    assert_eq!(world.client().execute_versioned(r#"
        const row = arguments[0], [view, invoice] = row.children;
        const left = view.getBoundingClientRect(), right = invoice.getBoundingClientRect();
        return Math.abs(left.top - right.top) < 1 && left.right < right.left
            && view.querySelector('svg') !== null && invoice.querySelector('svg') !== null;
    "#, vec![json!(actions)]).await.unwrap(), true);
    open_modal(world, &trigger).await;
    assert_eq!(
        element(world.client(), modal).await.text().await.unwrap(),
        on_detail
    );
    element(
        world.client(),
        Locator::Css("dialog[open] button[aria-label=Close]"),
    )
    .await
    .send_keys("\u{e00c}")
    .await
    .unwrap();
    assert_eq!(world.client().execute_versioned("return !document.querySelector('dialog[open]') && document.activeElement.getAttribute('aria-haspopup') === 'dialog'", vec![]).await.unwrap(), true);
    open_modal(world, &trigger).await;
}

#[then(
    "the direct invoice page keeps the original customer and item snapshots"
)]
async fn snapshots(world: &mut CatalogWebWorld) {
    api(
        world,
        "PUT",
        &format!("/api/v1/customers/{}", world.fixtures.customer),
        json!({
            "email":format!("{}@example.test", world.token),
            "full_name":"Renamed customer",
            "status":"active",
        }),
    )
    .await;
    api(
        world,
        "PUT",
        &format!("/api/v1/products/{}", world.fixtures.product),
        json!({
            "name":"Renamed product",
            "sku":format!("EDIT-{}", world.token),
            "category_id":world.fixtures.category,
            "brand_id":world.fixtures.brand,
            "price_vnd":900_000,
            "status":"active",
        }),
    )
    .await;
    api(
        world,
        "PUT",
        &format!(
            "/api/v1/customers/{}/addresses/{}",
            world.fixtures.customer, world.fixtures.address
        ),
        json!({
            "recipient_name":"Renamed recipient",
            "phone":"0901234567",
            "address_line":"Renamed address",
            "city":"Ho Chi Minh City",
        }),
    )
    .await;
    element(
        world.client(),
        Locator::XPath(
            "//dialog[@open]//a[normalize-space(.)='Open full page']",
        ),
    )
    .await
    .click()
    .await
    .unwrap();
    element(world.client(), Locator::Css("main .invoice-document")).await;
    assert_eq!(
        world.client().current_url().await.unwrap().path(),
        format!("/orders/{}/invoice", world.saved_id)
    );
    world.client().refresh().await.unwrap();
    let invoice =
        element(world.client(), Locator::Css(".invoice-document")).await;
    let text = invoice.text().await.unwrap();
    assert!(text.contains(&world.name("customer")));
    assert!(text.contains(&world.name("street")));
    assert!(text.contains(&world.name("order-product")));
    assert!(text.contains("250,000"));
    assert!(!text.contains("Renamed"));
}

#[given("a multi-page invoice order with Vietnamese item names")]
async fn long_order(world: &mut CatalogWebWorld) {
    open_browser(world, "/orders").await;
    fixtures::order(world).await;
    api(
        world,
        "PUT",
        &format!("/api/v1/customers/{}/addresses/{}", world.fixtures.customer, world.fixtures.address),
        json!({
            "recipient_name":"Nguyễn Thị Phương Anh",
            "phone":"0901234567",
            "address_line":"123 Đường Nguyễn Huệ, Phường Bến Nghé, gần cổng khu thương mại đối diện quảng trường",
            "city":"Thành phố Hồ Chí Minh",
        }),
    ).await;
    let mut items = Vec::new();
    for number in 1..=48 {
        let product = api(world, "POST", "/api/v1/products", json!({
            "sku":format!("PDF-{number:02}-{}",world.token),
            "name":format!("Cà phê rang xay số {number:02} dùng cho quầy pha chế và phục vụ khách"),
            "category_id":world.fixtures.category,
            "price_vnd":125_000,
            "status":"active",
        })).await;
        items.push(json!({"product_id":product["id"],"quantity":1}));
    }
    create(world, items).await;
    world
        .client()
        .execute_versioned(
            "localStorage.setItem('catalog-locale', 'vi')",
            vec![],
        )
        .await
        .unwrap();
    world.client().refresh().await.unwrap();
}

#[then(
    "the invoice fits a mobile viewport and prints every item in Vietnamese"
)]
async fn print_long_order(world: &mut CatalogWebWorld) {
    let detail = format!("/orders/{}", world.saved_id);
    go(world, &detail).await;
    world
        .client()
        .set_window_rect(0, 0, 390, 844)
        .await
        .unwrap();
    open_modal(
        world,
        "//main//button[normalize-space(.)='Xem phiếu đơn hàng']",
    )
    .await;
    assert_eq!(
        world.client().execute_async_versioned(r#"
            const done = arguments[arguments.length - 1];
            document.querySelector('dialog[open] img.invoice-logo').decode().then(() => done(true), () => done(false));
        "#, vec![]).await.unwrap(),
        true,
    );
    let fits = world.client().execute_versioned(r#"
        const dialog = document.querySelector('dialog[open]');
        const bounds = dialog.getBoundingClientRect();
        const logo = dialog.querySelector('img.invoice-logo');
        return bounds.left >= 0 && bounds.right <= innerWidth && bounds.height <= innerHeight
            && document.documentElement.scrollWidth <= innerWidth
            && logo.complete && logo.naturalWidth > 0
            && [...dialog.querySelectorAll('.invoice-actions button')].every(button => button.querySelector('svg'));
    "#, vec![]).await.unwrap();
    assert_eq!(fits, true);
    save_artifacts(world, "invoice", "modal-mobile").await;

    // ChromeDriver's PDF endpoint uses the same browser print engine.
    // Chromium supports this endpoint in headless mode.
    if is_headless() {
        check_long_pdf(capture_pdf(world, "modal").await);
        go(world, &format!("{detail}/invoice")).await;
        element(world.client(), Locator::Css(".invoice-document")).await;
        check_long_pdf(capture_pdf(world, "page").await);
    }
}

fn is_headless() -> bool {
    std::env::var("CATALOG_BDD_HEADED").as_deref() != Ok("1")
}

async fn capture_pdf(world: &CatalogWebWorld, surface: &str) -> Option<String> {
    let pdf = world.client().print(Default::default()).await.unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    if let Some(dir) = std::env::var_os("CATALOG_BDD_ARTIFACT_DIR") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path =
            dir.join(format!("order-{}-invoice-{surface}.pdf", world.saved_id));
        std::fs::write(path, &pdf).unwrap();
    }
    // Inspect the bytes even when the runner is not configured to retain artifacts.
    let mut reader = match Command::new("pdftotext")
        .args(["-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(reader) => reader,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return None;
        }
        Err(error) => panic!("inspect invoice PDF: {error}"),
    };
    reader.stdin.take().unwrap().write_all(&pdf).unwrap();
    let output = reader.wait_with_output().unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    Some(String::from_utf8(output.stdout).unwrap())
}

fn check_long_pdf(text: Option<String>) {
    let Some(text) = text else { return };
    assert!(text.contains("Nguyễn Thị Phương Anh"));
    assert!(text.contains("Đường Nguyễn Huệ"));
    assert!(text.contains("6.000.000"));
    for number in 1..=48 {
        assert!(
            text.contains(&format!("Cà phê rang xay số {number:02}")),
            "PDF missing row {number}"
        );
    }
    assert!(text.matches("SKU").count() > 1, "the table header repeats");
    assert!(!text.contains("Mở toàn trang"));
    assert!(!text.contains("Chọn Lưu dưới dạng PDF"));
}

#[then("opening a missing invoice shows an error and disables printing")]
async fn missing(world: &mut CatalogWebWorld) {
    let url = format!(
        "{}/orders/2147483647/invoice",
        world.app_url.trim_end_matches('/')
    );
    world.client().goto(&url).await.unwrap();
    element(world.client(), Locator::Css("main [role=alert]")).await;
    assert!(
        world
            .client()
            .find_all(Locator::Css(".invoice-document"))
            .await
            .unwrap()
            .is_empty()
    );
    element(
        world.client(),
        Locator::XPath("//main//button[normalize-space(.)='Retry']"),
    )
    .await;
}
