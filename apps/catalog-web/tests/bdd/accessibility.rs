use super::{fixtures, support::*};
use crate::CatalogWebWorld;
use cucumber::{given, then};
use fantoccini::Locator;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use tokio::process::Command;

const ACTIVE_OPTION_STAYS_VISIBLE: &str = r#"
  (() => {
    const activeId = document.activeElement.getAttribute('aria-activedescendant');
    const option = document.getElementById(activeId);
    const listbox = option?.parentElement;
    if (!listbox) return false;
    const optionBounds = option.getBoundingClientRect();
    const listboxBounds = listbox.getBoundingClientRect();
    return optionBounds.top >= listboxBounds.top - 1
      && optionBounds.bottom <= listboxBounds.bottom + 1;
  })()
"#;

const NO_RESULTS_KEEPS_FOCUS_ON_COMBOBOX: &str = r#"
  document.querySelector('[role=listbox] [role=status]')?.textContent.includes('No matching records')
    && document.activeElement?.getAttribute('role') === 'combobox'
"#;

const ACTIVE_OPTION_LABEL: &str = r#"
  const activeId = document.activeElement?.getAttribute('aria-activedescendant');
  return activeId
    ? document.getElementById(activeId)?.textContent.trim() ?? null
    : null
"#;

const ALL_OPTIONS_ARE_OUT_OF_TAB_ORDER: &str = r#"
  [...document.querySelectorAll('[role=option]')]
    .every(option => option.tabIndex === -1)
    && document.querySelectorAll('[role=option][aria-selected=true]').length === 1
"#;

const DELETE_DIALOG_RETURNS_FOCUS_TO_TRIGGER: &str = r#"
  !document.querySelector('[role=alertdialog]')
    && !document.querySelector('[inert]')
    && document.activeElement?.textContent.trim() === 'Delete record'
"#;

const CLOSED_DIALOG_RETURNS_FOCUS_TO_ROW_ACTION: &str = r#"
  !document.querySelector('[role=dialog]')
    && !document.querySelector('[inert]')
    && document.activeElement?.matches('tbody button[aria-label]')
"#;

const LOADED_OPTIONS_KEEP_FOCUS_ON_COMBOBOX: &str = r#"
  document.querySelectorAll('[role=listbox] [role=option]').length === 24
    && document.activeElement?.getAttribute('role') === 'combobox'
"#;

const COMBOBOX_CLOSES_WITHOUT_ACTIVE_DESCENDANT: &str = r#"
  document.activeElement?.getAttribute('aria-expanded') === 'false'
    && !document.activeElement.hasAttribute('aria-activedescendant')
"#;

const PUSH_CATEGORIES_ROUTE: &str = r#"
  history.pushState(null, '', '/categories');
  window.dispatchEvent(new PopStateEvent('popstate'))
"#;

const BACKGROUND_IS_INERT_DURING_DIALOG: &str = r#"
  document.querySelector('header').closest('[inert]')
    && !document.querySelector('[role=alertdialog]').closest('[inert]')
"#;

const FOCUS_STAYS_INSIDE_DELETE_DIALOG: &str = r#"
  document.activeElement?.closest('[role=alertdialog]')
    && document.activeElement.textContent.trim() === 'Delete record'
"#;

const CATEGORIES_ROUTE_CLEARS_DIALOG_LOCK: &str = r#"
  location.pathname === '/categories'
    && !document.querySelector('[role=dialog]')
    && !document.querySelector('[inert]')
"#;

async fn until(world: &CatalogWebWorld, expression: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if world
            .client()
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

async fn keys(world: &CatalogWebWorld, keys: &str) {
    world
        .client()
        .active_element()
        .await
        .unwrap()
        .send_keys(keys)
        .await
        .unwrap();
    if std::env::var("CATALOG_BDD_HEADED").as_deref() == Ok("1") {
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
}

// Chrome's accessibility tree is separate evidence from DOM attributes. These
// assertions do not substitute for an actual screen reader announcement audit.
async fn ax(world: &CatalogWebWorld, name: &str, role: &str, label: &str) {
    let session = world.client().session_id().await.unwrap().unwrap();
    let endpoint = format!(
        "{}/session/{session}/goog/cdp/execute",
        std::env::var("WEBDRIVER_URL")
            .unwrap()
            .trim_end_matches('/')
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    let report = loop {
        let output = Command::new("curl")
            .args([
                "--fail",
                "--silent",
                "--show-error",
                "--max-time",
                "2",
                "-H",
                "Content-Type: application/json",
                "--data",
                r#"{"cmd":"Accessibility.getFullAXTree","params":{}}"#,
                &endpoint,
            ])
            .output()
            .await
            .unwrap();
        assert!(
            output.status.success(),
            "CDP accessibility tree request failed"
        );
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        let nodes = report["value"]["nodes"].as_array().expect("CDP AX nodes");
        if nodes.iter().any(|node| {
            node["ignored"] == false
                && node["role"]["value"] == role
                && node["name"]["value"]
                    .as_str()
                    .is_some_and(|value| value.contains(label))
        }) {
            break report;
        }
        assert!(
            Instant::now() < deadline,
            "AX tree missing {role} named {label}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    };
    if let Ok(dir) = std::env::var("CATALOG_BDD_ARTIFACT_DIR") {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            format!("{dir}/{}-{name}-ax.json", world.token),
            serde_json::to_vec_pretty(&report).unwrap(),
        )
        .unwrap();
    }
    if let Ok(dir) = std::env::var("CATALOG_BDD_ARTIFACT_DIR") {
        std::fs::write(
            format!("{dir}/{}-{name}.png", world.token),
            world.client().screenshot().await.unwrap(),
        )
        .unwrap();
    }
}

#[given(expr = "accessibility fixtures at viewport width {int}")]
async fn setup(world: &mut CatalogWebWorld, width: u32) {
    open_browser(world, "/products").await;
    world
        .client()
        .set_window_rect(0, 0, width, 900)
        .await
        .unwrap();
    fixtures::catalog(world).await;
    world.accessibility_records.extend([
        format!("/api/v1/categories/{}", world.fixtures.category),
        format!("/api/v1/categories/{}", world.fixtures.other_category),
        format!("/api/v1/brands/{}", world.fixtures.brand),
        format!("/api/v1/tags/{}", world.fixtures.tag),
    ]);
    world.saved_id = fixtures::product(
        world,
        "a11y-product",
        world.fixtures.category,
        "active",
    )
    .await;
    world
        .accessibility_records
        .push(format!("/api/v1/products/{}", world.saved_id));
    let mut tags = vec![world.fixtures.tag];
    for index in 0..5 {
        tags.push(
            api(
                world,
                "POST",
                "/api/v1/tags",
                json!({"name":world.name(&format!("a11y-tag-{index}"))}),
            )
            .await["id"]
                .as_i64()
                .unwrap(),
        );
    }
    world
        .accessibility_records
        .extend(tags.iter().skip(1).map(|id| format!("/api/v1/tags/{id}")));
    api(
        world,
        "PUT",
        &format!("/api/v1/products/{}/tags", world.saved_id),
        json!({"tag_ids":tags}),
    )
    .await;
    for index in 0..22 {
        let id = api(
            world,
            "POST",
            "/api/v1/categories",
            json!({"name":world.name(&format!("a11y-category-{index:02}"))}),
        )
        .await["id"]
            .as_i64()
            .unwrap();
        world
            .accessibility_records
            .push(format!("/api/v1/categories/{id}"));
    }
}

#[then(
    "confirmation and tag dialogs contain keyboard focus and isolate the background"
)]
async fn dialogs(world: &mut CatalogWebWorld) {
    // Product delete confirmation is cancelled, so the fixture is retained.
    go(world, &format!("/products/{}", world.saved_id)).await;
    click(world.client(), "Delete record").await;
    until(
        world,
        "document.activeElement?.textContent.trim()==='Cancel'",
    )
    .await;
    ax(world, "confirm", "alertdialog", "Delete").await;
    until(world, BACKGROUND_IS_INERT_DURING_DIALOG).await;
    // Programmatic background focus must also be rejected by inert.
    world
        .client()
        .execute_versioned(
            "document.querySelector('header input').focus()",
            vec![],
        )
        .await
        .unwrap();
    until(
        world,
        "document.activeElement?.textContent.trim()==='Cancel'",
    )
    .await;
    keys(world, "\u{e008}\u{e004}\u{e000}").await; // Shift+Tab wraps to confirm.
    until(world, FOCUS_STAYS_INSIDE_DELETE_DIALOG).await;
    keys(world, "\u{e004}").await;
    until(
        world,
        "document.activeElement?.textContent.trim()==='Cancel'",
    )
    .await;
    keys(world, "\u{e004}\u{e004}").await;
    until(
        world,
        "document.activeElement?.textContent.trim()==='Cancel'",
    )
    .await;
    keys(world, "\u{e00c}").await;
    until(world, DELETE_DIALOG_RETURNS_FOCUS_TO_TRIGGER).await;

    go(world, "/products").await;
    let trigger =
        element(world.client(), Locator::Css("tbody button[aria-label]")).await;
    trigger.click().await.unwrap();
    until(
        world,
        "document.activeElement?.getAttribute('role')==='dialog'",
    )
    .await;
    ax(world, "tags", "dialog", "Product tags").await;
    keys(world, "\u{e008}\u{e004}\u{e000}").await;
    until(
        world,
        "document.activeElement?.getAttribute('aria-label')==='Close'",
    )
    .await;
    keys(world, "\u{e004}").await;
    until(
        world,
        "document.activeElement?.getAttribute('aria-label')==='Close'",
    )
    .await;
    keys(world, "\u{e00c}").await;
    until(world, CLOSED_DIALOG_RETURNS_FOCUS_TO_ROW_ACTION).await;
    // Route disposal must clear background locks as well as normal close.
    trigger.send_keys("\u{e007}").await.unwrap();
    until(
        world,
        "document.querySelector('[role=dialog]') && document.querySelector('[inert]')",
    )
    .await;
    world
        .client()
        .execute_versioned(PUSH_CATEGORIES_ROUTE, vec![])
        .await
        .unwrap();
    until(world, CATEGORIES_ROUTE_CLEARS_DIALOG_LOCK).await;
}

async fn category(world: &CatalogWebWorld) -> fantoccini::elements::Element {
    element(
        world.client(),
        Locator::Css("main input[role=combobox][aria-label=Category]"),
    )
    .await
}

#[then("relationship options and load more work through the keyboard")]
async fn picker(world: &mut CatalogWebWorld) {
    go(world, "/products/new").await;
    let input = category(world).await;
    input.click().await.unwrap();
    // Scope the page to this scenario, independent of data left by earlier scenarios.
    input.send_keys(&world.token).await.unwrap();
    until(
        world,
        "document.querySelectorAll('[role=listbox] [role=option]').length===20",
    )
    .await;
    ax(world, "picker", "combobox", "Category").await;
    input.send_keys("\u{e013}").await.unwrap(); // ArrowUp starts at last option.
    until(world, "document.getElementById(document.activeElement.getAttribute('aria-activedescendant'))?.id.endsWith('-19')").await;
    until(world, ACTIVE_OPTION_STAYS_VISIBLE).await;
    input.send_keys("\u{e015}\u{e013}").await.unwrap(); // Clamp at last then move back.
    until(world, "document.getElementById(document.activeElement.getAttribute('aria-activedescendant'))?.id.endsWith('-18')").await;
    until(world, ALL_OPTIONS_ARE_OUT_OF_TAB_ORDER).await;
    keys(world, "\u{e004}").await;
    until(world, "document.activeElement?.textContent.trim()==='Load more' && document.querySelector('[role=listbox]')").await;
    keys(world, "\u{e007}").await;
    until(world, LOADED_OPTIONS_KEEP_FOCUS_ON_COMBOBOX).await;
    keys(world, "\u{e013}").await;
    until(
        world,
        "!!document.activeElement?.getAttribute('aria-activedescendant')",
    )
    .await;
    let active = world
        .client()
        .execute_versioned(ACTIVE_OPTION_LABEL, vec![])
        .await
        .unwrap();
    keys(world, "\u{e007}").await;
    until(world, COMBOBOX_CLOSES_WITHOUT_ACTIVE_DESCENDANT).await;
    assert_eq!(
        input
            .prop("value")
            .await
            .unwrap()
            .map(Value::String)
            .unwrap(),
        active
    );
    keys(world, "\u{e004}").await;
    until(
        world,
        "document.activeElement?.getAttribute('aria-label')?.startsWith('Brand')",
    )
    .await;
    // Closed local picker opens with arrows; Escape preserves the selected value.
    let status = element(
        world.client(),
        Locator::Css("main input[role=combobox][aria-label=Status]"),
    )
    .await;
    status.click().await.unwrap();
    status
        .send_keys("\u{e00c}\u{e015}\u{e015}\u{e007}")
        .await
        .unwrap();
    let value = status.prop("value").await.unwrap();
    status.send_keys("\u{e015}\u{e00c}").await.unwrap();
    assert_eq!(status.prop("value").await.unwrap(), value);
    until(
        world,
        "document.activeElement?.getAttribute('aria-expanded')==='false'",
    )
    .await;
}

#[then("lookup failure can be retried through the keyboard")]
async fn retry(world: &mut CatalogWebWorld) {
    world.client().execute_versioned(r#"
      const original=window.fetch; window.__a11yFailed=false;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        if(url.pathname==='/api/v1/lookups/categories' && url.searchParams.get('q')==='a11y-retry' && !window.__a11yFailed) {
          window.__a11yFailed=true; return Promise.reject(new TypeError('a11y controlled failure'));
        }
        return original(input,options);
      };
    "#, vec![]).await.unwrap();
    let input = category(world).await;
    input.click().await.unwrap();
    input.send_keys("a11y-retry").await.unwrap();
    until(world, "[...document.querySelectorAll('main [role=alert]')].some(e=>e.textContent.includes('a11y controlled failure'))").await;
    keys(world, "\u{e004}").await;
    until(
        world,
        "document.activeElement?.textContent.trim()==='Retry'",
    )
    .await;
    keys(world, "\u{e007}").await;
    until(world, NO_RESULTS_KEEPS_FOCUS_ON_COMBOBOX).await;
    keys(world, "\u{e015}").await;
    until(
        world,
        "!document.activeElement.hasAttribute('aria-activedescendant')",
    )
    .await;
    keys(world, "\u{e00c}\u{e004}").await;
    until(
        world,
        "document.activeElement?.getAttribute('aria-label')?.startsWith('Brand')",
    )
    .await;
}

/// Keep large lookup fixtures from changing pagination in subsequent scenarios.
/// Only the paths registered by this scenario are removed, on the disposable API.
pub(crate) async fn cleanup(world: &CatalogWebWorld) {
    let mut paths = world.accessibility_records.iter().collect::<Vec<_>>();
    paths.sort_by_key(|path| {
        if path.starts_with("/api/v1/products/") {
            0
        } else if path.starts_with("/api/v1/tags/") {
            1
        } else {
            2
        }
    });
    for path in paths {
        api(world, "DELETE", path, json!(null)).await;
    }
}
