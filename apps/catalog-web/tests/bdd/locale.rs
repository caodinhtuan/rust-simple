use super::support::*;
use crate::CatalogWebWorld;
use cucumber::{given, then};
use fantoccini::Locator;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

const LOCALE_ERROR_LISTENERS: &str = r#"
  window.__localeUnhandled = [];
  addEventListener('error', event => window.__localeUnhandled.push(event.message));
  addEventListener('unhandledrejection', event =>
    window.__localeUnhandled.push(String(event.reason))
  );
"#;

const CACHED_LOCALE_STATE_IS_UNCHANGED: &str = r#"
  return window.__beforeCached === window.__viRequests
    && performance.timeOrigin === window.__initialNavigation
    && !document.querySelector('header [role=alert]')
"#;

const PRODUCT_FORM_VALUES: &str = r#"
  return [...document.querySelectorAll('main input[data-testid]')]
    .map(input => [input.dataset.testid, input.value])
"#;

const MOBILE_NAVIGATION_BUTTON_IS_VISIBLE: &str = r#"
  (() => {
    const button = document.querySelector('nav button[aria-expanded]');
    const bounds = button?.getBoundingClientRect();
    return bounds && bounds.width > 0 && bounds.left >= 0 && bounds.right <= innerWidth;
  })()
"#;

const STORE_UNKNOWN_LOCALE_AND_DARK_THEME: &str = r#"
  localStorage.setItem('catalog-locale', '../../unknown');
  localStorage.setItem('catalog-theme', 'dark')
"#;

const DEFAULT_LOCALE_AND_THEME_ARE_RESTORED: &str = r#"
  document.documentElement.lang === 'en'
    && localStorage.getItem('catalog-locale') === 'en'
    && document.documentElement.dataset.theme === 'dark'
"#;

const STORE_VIETNAMESE_AND_DARK_THEME: &str = r#"
  localStorage.setItem('catalog-locale', 'vi');
  localStorage.setItem('catalog-theme', 'dark')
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
            "locale condition not reached: {expression}"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn choose(world: &CatalogWebWorld, label: &str) {
    let input =
        element(world.client(), Locator::Css("header label input")).await;
    input.click().await.unwrap();
    replace_input(&input, "").await;
    choose_open_option(world.client(), label).await;
}

fn cdp(world: &CatalogWebWorld, session: &str, command: &str, params: Value) {
    let _ = world;
    let endpoint = format!(
        "{}/session/{session}/goog/cdp/execute",
        std::env::var("WEBDRIVER_URL")
            .unwrap()
            .trim_end_matches('/')
    );
    let output = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "20",
            "-H",
            "Content-Type: application/json",
            "--data",
            &json!({"cmd":command,"params":params}).to_string(),
            &endpoint,
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "CDP: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(result["value"]["error"].is_null(), "{result}");
}

#[given("the runtime locale acceptance browser is open")]
async fn open(world: &mut CatalogWebWorld) {
    open_browser(world, "/products").await;
    let script = LOCALE_ERROR_LISTENERS;
    let session = world.client().session_id().await.unwrap().unwrap();
    cdp(
        world,
        &session,
        "Page.addScriptToEvaluateOnNewDocument",
        json!({"source":script}),
    );
    world
        .client()
        .execute_versioned(script, vec![])
        .await
        .unwrap();
}

fn dist() -> PathBuf {
    assert_eq!(std::env::var("CATALOG_BDD_DISPOSABLE").as_deref(), Ok("1"));
    PathBuf::from(std::env::var("CATALOG_BDD_RUN_DIR").unwrap()).join("dist")
}

fn binary_hashes() -> String {
    let mut files: Vec<_> = std::fs::read_dir(dist())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "wasm" || e == "js"))
        .collect();
    files.sort();
    assert!(
        files
            .iter()
            .any(|p| p.extension().is_some_and(|e| e == "wasm"))
    );
    let output = Command::new("sha256sum").args(files).output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

pub(crate) fn cleanup(world: &mut CatalogWebWorld) {
    for (path, original) in world.locale_assets.drain(..) {
        if let Some(bytes) = original {
            std::fs::write(path, bytes).unwrap();
        } else {
            std::fs::remove_file(path).unwrap();
        }
    }
}

#[then("a third locale published only as assets works without rebuilding")]
async fn assets(world: &mut CatalogWebWorld) {
    let before = binary_hashes();
    let manifest_path = dist().join("locales/manifest.json");
    let original = std::fs::read(&manifest_path).unwrap();
    let mut manifest: Value = serde_json::from_slice(&original).unwrap();
    world
        .locale_assets
        .push((manifest_path.clone(), Some(original)));
    manifest["locales"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"fr","native_name":"Français"}));
    let ftl_path = dist().join("locales/fr.ftl");
    world
        .locale_assets
        .push((ftl_path.clone(), std::fs::read(&ftl_path).ok()));
    const FRENCH_TEST_MESSAGES: &str = "ui-products = Catalogue de produits avec une description volontairement très longue\n\
ui-language-label = Langue\n\
ui-resource-products-description = <img src=x onerror=alert(1)>\n\
ui-placeholder-name = <img src=x onerror=alert(1)>\n";
    std::fs::write(&ftl_path, FRENCH_TEST_MESSAGES).unwrap();
    std::fs::write(&manifest_path, serde_json::to_vec(&manifest).unwrap())
        .unwrap();
    world.client().refresh().await.unwrap();
    choose(world, "Français").await;
    until(world, "document.documentElement.lang==='fr'").await;
    wait_for_text(world.client(), "Catalogue de produits").await;
    // Missing French messages use English source text. Route and theme remain independent.
    wait_for_text(world.client(), "Add product").await;
    wait_for_text(world.client(), "<img src=x onerror=alert(1)>").await;
    assert_eq!(
        world
            .client()
            .execute_versioned(
                "return document.querySelectorAll('main img').length",
                vec![]
            )
            .await
            .unwrap(),
        json!(0)
    );
    let navigation = world
        .client()
        .execute_versioned("return performance.timeOrigin", vec![])
        .await
        .unwrap();
    for width in [1440, 390] {
        world.client().set_window_size(width, 1000).await.unwrap();
        for theme in ["dark", "light"] {
            world
                .client()
                .execute_versioned(
                    "document.documentElement.dataset.theme=arguments[0]",
                    vec![json!(theme)],
                )
                .await
                .unwrap();
            let screenshot = world.client().screenshot().await.unwrap();
            std::fs::write(
                dist()
                    .parent()
                    .unwrap()
                    .join(format!("locale-fr-{width}-{theme}.png")),
                screenshot,
            )
            .unwrap();
            assert_eq!(
                world
                    .client()
                    .execute_versioned(
                        "return document.documentElement.scrollWidth<=innerWidth",
                        vec![]
                    )
                    .await
                    .unwrap(),
                json!(true)
            );
        }
    }
    world.client().set_window_size(1440, 1000).await.unwrap();
    // The sidebar animates back from its mobile off-screen position. Wait for
    // its desktop control to be on-screen before WebDriver clicks it.
    until(world, MOBILE_NAVIGATION_BUTTON_IS_VISIBLE).await;
    element(world.client(), Locator::Css("nav button[aria-expanded]"))
        .await
        .click()
        .await
        .unwrap();
    assert_eq!(
        world
            .client()
            .execute_versioned(
                "return document.documentElement.scrollWidth<=innerWidth",
                vec![]
            )
            .await
            .unwrap(),
        json!(true)
    );
    click(world.client(), "Add product").await;
    let input = element(
        world.client(),
        Locator::Css("input[data-testid='field-name']"),
    )
    .await;
    assert_eq!(
        input.attr("placeholder").await.unwrap().as_deref(),
        Some("<img src=x onerror=alert(1)>")
    );
    assert_eq!(
        world
            .client()
            .execute_versioned(
                "return !!document.querySelector('main img')",
                vec![]
            )
            .await
            .unwrap(),
        json!(false)
    );
    assert_eq!(
        world
            .client()
            .execute_versioned("return performance.timeOrigin", vec![])
            .await
            .unwrap(),
        navigation
    );
    world.client().refresh().await.unwrap();
    until(
        world,
        "document.documentElement.lang==='fr' && localStorage.getItem('catalog-locale')==='fr'",
    )
    .await;
    assert_eq!(
        before,
        binary_hashes(),
        "publishing locale assets changed a WASM/JS binary"
    );
    assert_eq!(
        world
            .client()
            .execute_versioned("return window.__localeUnhandled", vec![])
            .await
            .unwrap(),
        json!([])
    );
    let report = json!({
        "only_changes": ["locales/manifest.json", "locales/fr.ftl"],
        "binary_sha256_before": before,
        "binary_sha256_after": binary_hashes(),
        "viewports": [1440, 390],
        "fallback": true,
        "text_only": true,
        "reload": true,
    });
    std::fs::write(
        dist().parent().unwrap().join("locale-assets-report.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}

#[then(
    "failed locale switches retain English and cached Vietnamese works offline"
)]
async fn switch(world: &mut CatalogWebWorld) {
    world.client().execute_versioned(r#"
        const original=window.fetch; window.__localeMode='http'; window.__viRequests=0;
        window.fetch=(input,options)=>{
            const path=new URL(typeof input==='string'?input:input.url,location.href).pathname;
            if(path==='/locales/vi.ftl') {
                window.__viRequests++;
                if(window.__localeMode==='http') return Promise.resolve(new Response('',{status:404}));
                if(window.__localeMode==='parse') return Promise.resolve(new Response('broken = {'));
                if(window.__localeMode==='offline') return Promise.reject(new TypeError('offline locale fixture'));
            }
            return original(input,options);
        };
        window.__initialNavigation=performance.timeOrigin;
    "#,vec![]).await.unwrap();
    for mode in ["http", "parse", "offline"] {
        world
            .client()
            .execute_versioned(
                "window.__localeMode=arguments[0]",
                vec![json!(mode)],
            )
            .await
            .unwrap();
        choose(world, "Tiếng Việt").await;
        element(world.client(), Locator::Css("header [role=alert]")).await;
        assert_eq!(
            world
                .client()
                .execute_versioned(
                    "return document.documentElement.lang === 'en' && localStorage.getItem('catalog-locale') === 'en'",
                    vec![],
                )
                .await
                .unwrap(),
            json!(true)
        );
    }
    world
        .client()
        .execute_versioned("window.__localeMode='ok'", vec![])
        .await
        .unwrap();
    choose(world, "Tiếng Việt").await;
    until(world, "document.documentElement.lang==='vi'").await;
    choose(world, "English").await;
    until(world, "document.documentElement.lang==='en'").await;
    world
        .client()
        .execute_versioned(
            "window.__localeMode='offline';window.__beforeCached=window.__viRequests",
            vec![],
        )
        .await
        .unwrap();
    choose(world, "Tiếng Việt").await;
    until(world, "document.documentElement.lang==='vi'").await;
    assert_eq!(
        world
            .client()
            .execute_versioned(CACHED_LOCALE_STATE_IS_UNCHANGED, vec![])
            .await
            .unwrap(),
        json!(true)
    );
}

#[then(regex = r#"^startup locale failure "([^"]+)" is recoverable$"#)]
async fn startup(world: &mut CatalogWebWorld, fault: String) {
    world
        .client()
        .execute_versioned(STORE_VIETNAMESE_AND_DARK_THEME, vec![])
        .await
        .unwrap();
    let script = format!(
        r#"
        const original=window.fetch; const fault={};
        window.fetch=(input,options)=>{{
            const path=new URL(typeof input==='string'?input:input.url,location.href).pathname;
            if(path==='/locales/manifest.json' && fault==='manifest-http') return Promise.resolve(new Response('',{{status:503}}));
            if(path==='/locales/manifest.json' && fault==='manifest-json') return Promise.resolve(new Response('{{invalid'));
            if(path==='/locales/vi.ftl' && fault==='vi-http') return Promise.resolve(new Response('',{{status:404}}));
            if(path==='/locales/vi.ftl' && fault==='vi-parse') return Promise.resolve(new Response('broken = {{'));
            if(path==='/locales/en.ftl' && fault==='en-network') return Promise.reject(new TypeError('offline source fixture'));
            return original(input,options);
        }};
    "#,
        json!(fault)
    );
    let session = world.client().session_id().await.unwrap().unwrap();
    cdp(
        world,
        &session,
        "Page.addScriptToEvaluateOnNewDocument",
        json!({"source":script}),
    );
    world.client().refresh().await.unwrap();
    // English/Vietnamese now have embedded startup bundles. Asset faults keep
    // the saved Vietnamese locale usable and visible rather than forcing English
    // or replacing the shell with a fatal recovery screen.
    until(
        world,
        "document.documentElement.lang==='vi' && localStorage.getItem('catalog-locale')==='vi'",
    )
    .await;
    element(world.client(), Locator::Css("header")).await;
    let warning = element(
        world.client(),
        Locator::XPath(
            "//*[@role='status'][contains(normalize-space(.),'Không tải được danh sách ngôn ngữ')]",
        ),
    )
    .await;
    assert!(warning.is_displayed().await.unwrap());
    wait_for_text(world.client(), "Sản phẩm").await;
    if fault == "en-network" {
        choose(world, "English").await;
        until(world, "document.documentElement.lang==='en'").await;
        wait_for_text(world.client(), "Products").await;
    }
    assert_eq!(
        world
            .client()
            .execute_versioned(
                "return document.documentElement.dataset.theme",
                vec![]
            )
            .await
            .unwrap(),
        json!("dark")
    );
}

#[then("an unpublished stored locale recovers without changing the theme")]
async fn removed(world: &mut CatalogWebWorld) {
    world
        .client()
        .execute_versioned(STORE_UNKNOWN_LOCALE_AND_DARK_THEME, vec![])
        .await
        .unwrap();
    world.client().refresh().await.unwrap();
    until(world, DEFAULT_LOCALE_AND_THEME_ARE_RESTORED).await;
    wait_for_text(world.client(), "Products").await;
}

#[then(
    "English and Vietnamese formatting preserve product data and translate validation"
)]
async fn formatting(world: &mut CatalogWebWorld) {
    super::fixtures::catalog(world).await;
    let id = super::fixtures::product(
        world,
        "locale-product",
        world.fixtures.category,
        "active",
    )
    .await;
    world.accessibility_records.extend([
        format!("/api/v1/products/{id}"),
        format!("/api/v1/categories/{}", world.fixtures.category),
        format!("/api/v1/categories/{}", world.fixtures.other_category),
        format!("/api/v1/brands/{}", world.fixtures.brand),
        format!("/api/v1/tags/{}", world.fixtures.tag),
    ]);
    let path = format!("/api/v1/products/{id}");
    let original = api(world, "GET", &path, json!(null)).await;
    go(world, "/products").await;
    for (locale, label, expected) in
        [("en", "English", "Showing"), ("vi", "Tiếng Việt", "Hiển thị")]
    {
        choose(world, label).await;
        until(
            world,
            &format!("document.documentElement.lang==='{}'", locale),
        )
        .await;
        wait_for_text(world.client(), expected).await;
    }
    go(world, &format!("/products/{id}")).await;
    for (locale, label) in [("en", "English"), ("vi", "Tiếng Việt")] {
        choose(world, label).await;
        until(
            world,
            &format!("document.documentElement.lang==='{}'", locale),
        )
        .await;
        let expected = world
            .client()
            .execute_versioned(
                r#"
            const [locale,created]=arguments;
            return {
                money: new Intl.NumberFormat(locale, {
                    style: 'currency',
                    currency: 'VND',
                    currencyDisplay: 'code',
                    maximumFractionDigits: 0,
                }).format(125000),
                date: new Intl.DateTimeFormat(locale, {
                    year: 'numeric',
                    month: '2-digit',
                    day: '2-digit',
                    hour: '2-digit',
                    minute: '2-digit',
                    second: '2-digit',
                    hourCycle: 'h23',
                    timeZone: 'Asia/Ho_Chi_Minh',
                }).format(new Date(created))
            };
        "#,
                vec![json!(locale), original["created_at"].clone()],
            )
            .await
            .unwrap();
        // Assert exact Intl strings in DOM textContent, preserving NBSP and bidi marks.
        for key in ["money", "date"] {
            assert_eq!(
                world
                    .client()
                    .execute_versioned(
                        "return document.querySelector('main').textContent.includes(arguments[0])",
                        vec![expected[key].clone()]
                    )
                    .await
                    .unwrap(),
                json!(true),
                "{locale} {key}: {expected}"
            );
        }
    }
    go(world, &format!("/products/{id}/edit")).await;
    fill(world.client(), "name", &world.name("locale-product")).await;
    let raw_before = world
        .client()
        .execute_versioned(PRODUCT_FORM_VALUES, vec![])
        .await
        .unwrap();
    choose(world, "English").await;
    until(world, "document.documentElement.lang==='en'").await;
    assert_eq!(
        world
            .client()
            .execute_versioned(PRODUCT_FORM_VALUES, vec![])
            .await
            .unwrap(),
        raw_before
    );
    choose(world, "Tiếng Việt").await;
    until(world, "document.documentElement.lang==='vi'").await;
    submit(world.client()).await;
    element(world.client(), Locator::Css("main h1")).await;
    let deadline = Instant::now() + Duration::from_secs(20);
    while world
        .client()
        .current_url()
        .await
        .unwrap()
        .path()
        .ends_with("/edit")
    {
        assert!(Instant::now() < deadline, "product did not save");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let saved = api(world, "GET", &path, json!(null)).await;
    for key in ["name", "sku", "price_vnd", "category_id", "brand_id", "status"]
    {
        assert_eq!(saved[key], original[key], "locale changed {key}");
    }
    go(world, "/categories/new").await;
    fill(world.client(), "name", &"x".repeat(101)).await;
    submit(world.client()).await;
    let error =
        element(world.client(), Locator::Css("main [role=alert]")).await;
    assert!(error.text().await.unwrap().contains("100 ký tự"));
    choose(world, "English").await;
    until(world, "document.documentElement.lang==='en'").await;
    until(world,"[...document.querySelectorAll('main [role=alert]')].some(e=>e.textContent.includes('100 characters'))").await;
}

#[then("dashboard status labels change language without refetching data")]
async fn chart_labels(world: &mut CatalogWebWorld) {
    world.client().execute_versioned(r#"
        const original=window.fetch; window.__localeSummaryReads=0;
        window.fetch=(input,options)=>{
            const path=new URL(typeof input==='string'?input:input.url,location.href).pathname;
            if(path==='/api/v1/dashboard/summary') {
                window.__localeSummaryReads++;
                const body = {
                    orders: [{label: 'draft', value: 2}],
                    products: [{label: 'active', value: 2}],
                    warehouses: [{label: 'active', value: 2}],
                    stock: [{label: 'Locale fixture', value: 2}],
                };
                return Promise.resolve(new Response(JSON.stringify(body), {
                    headers: {'Content-Type': 'application/json'},
                }));
            }
            return original(input,options);
        };
    "#,vec![]).await.unwrap();
    element(world.client(), Locator::Css("header a[href='/']"))
        .await
        .click()
        .await
        .unwrap();
    wait_for_text(world.client(), "Draft").await;
    choose(world, "Tiếng Việt").await;
    until(world, "document.documentElement.lang==='vi'").await;
    wait_for_text(world.client(), "Bản nháp").await;
    wait_for_text(world.client(), "Locale fixture").await;
    choose(world, "English").await;
    until(world, "document.documentElement.lang==='en'").await;
    wait_for_text(world.client(), "Draft").await;
    assert_eq!(
        world
            .client()
            .execute_versioned("return window.__localeSummaryReads", vec![])
            .await
            .unwrap(),
        json!(1)
    );
}
