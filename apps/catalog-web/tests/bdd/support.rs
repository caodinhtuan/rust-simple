use crate::CatalogWebWorld;
use fantoccini::{
    Client, ClientBuilder, Locator, elements::Element, wd::Capabilities,
};
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub async fn open_browser(world: &mut CatalogWebWorld, path: &str) {
    let webdriver = std::env::var("WEBDRIVER_URL").expect("set WEBDRIVER_URL");
    let mut capabilities = Capabilities::new();
    let mut args = vec![
        "--headless=new",
        "--disable-dev-shm-usage",
        "--window-size=1440,1000",
    ];
    if std::env::var("CATALOG_BDD_XEPHYR").as_deref() == Ok("1") {
        // Keep callbacks deterministic when the nested renderer is occluded.
        args.extend([
            "--disable-background-timer-throttling",
            "--disable-renderer-backgrounding",
            "--disable-backgrounding-occluded-windows",
            "--disable-features=IntensiveWakeUpThrottling,ThrottleJavascriptTimersInBackground",
        ]);
    }
    if std::env::var("CATALOG_BDD_NO_SANDBOX").as_deref() == Ok("1") {
        args.push("--no-sandbox");
    }
    if std::env::var("CATALOG_BDD_HEADED").as_deref() == Ok("1") {
        args.retain(|arg| *arg != "--headless=new");
        args.push("--force-renderer-accessibility");
    }
    let mut chrome = json!({"args": args});
    if let Ok(binary) = std::env::var("CHROME_BINARY") {
        chrome["binary"] = json!(binary);
    }
    capabilities.insert("goog:chromeOptions".into(), chrome);
    capabilities.insert("browserName".into(), json!("chrome"));
    let mut builder = ClientBuilder::rustls().expect("WebDriver TLS");
    builder.capabilities(capabilities);
    let client = builder
        .connect(&webdriver)
        .await
        .expect("connect to ChromeDriver");
    world.client = Some(client);
    let client = world.client();
    client.goto(&world.app_url).await.expect("open test app");
    client
        .execute_versioned(
            "localStorage.setItem('catalog-locale','en')",
            vec![],
        )
        .await
        .unwrap();
    go(world, path).await;
    // The Swagger link also has a title for connection status. Select the
    // configured origin explicitly so tooltip changes cannot bypass this guard.
    let endpoint =
        element(client, Locator::Css("[data-testid='api-base-url']"))
            .await
            .attr("title")
            .await
            .unwrap()
            .unwrap();
    assert_eq!(
        endpoint.trim_end_matches('/'),
        world.api_url.trim_end_matches('/'),
        "WASM points at a different API; refusing to run mutations"
    );
    let version = std::env::var("CATALOG_BDD_API_VERSION")
        .unwrap_or_else(|_| "v1".into());
    let docs = element(client, Locator::Css("header a[target='_blank']"))
        .await
        .attr("href")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        docs.trim_end_matches('/'),
        format!("{}/docs/{version}", world.api_url.trim_end_matches('/')),
        "WASM points at a different API version; refusing to run mutations"
    );
}

pub async fn go(world: &CatalogWebWorld, path: &str) {
    world
        .client()
        .goto(&format!("{}{path}", world.app_url.trim_end_matches('/')))
        .await
        .unwrap();
    element(world.client(), Locator::Css("main h1, main h2")).await;
}

pub async fn element(client: &Client, locator: Locator<'_>) -> Element {
    client
        .wait()
        .at_most(Duration::from_secs(20))
        .for_element(locator)
        .await
        .expect("UI element available")
}

pub async fn wait_for_text(client: &Client, expected: &str) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(body) = client.find(Locator::Css("main")).await
            && body.text().await.is_ok_and(|text| {
                text.replace(
                    ['\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}'],
                    "",
                )
                .contains(expected)
            })
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for visible text {expected:?}; URL={:?}",
            client.current_url().await
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub async fn click(client: &Client, label: &str) {
    // A user can dismiss transient notifications before pressing a header action.
    // Do not use JavaScript clicks through overlays: exercise the visible control.
    for toast in client
        .find_all(Locator::Css("button[aria-label='Dismiss notification']"))
        .await
        .unwrap()
    {
        if toast.is_displayed().await.unwrap_or(false) {
            let _ = toast.click().await;
        }
    }
    element(
        client,
        Locator::XPath(&format!(
            "//main//button[normalize-space(.)='{label}']"
        )),
    )
    .await
    .click()
    .await
    .unwrap();
}

pub async fn fill(client: &Client, name: &str, value: &str) {
    let input = element(
        client,
        Locator::Css(&format!("[data-testid='field-{name}']")),
    )
    .await;
    let deadline = Instant::now() + Duration::from_secs(20);
    while !input.is_enabled().await.unwrap() {
        assert!(
            Instant::now() < deadline,
            "field {name} did not become editable"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    replace_input(&input, value).await;
}

/// Replace an input value with the platform's select-all modifier.
pub async fn replace_input(input: &Element, value: &str) {
    let select_all = if cfg!(target_os = "macos") {
        "\u{e03d}a\u{e000}\u{e003}"
    } else {
        "\u{e009}a\u{e000}\u{e003}"
    };
    input.click().await.unwrap();
    input.send_keys(select_all).await.unwrap();
    input.send_keys(value).await.unwrap();
}

/// Choose by visible label and text, waiting for the debounced remote results.
pub async fn choose(client: &Client, label: &str, option: &str) {
    let locator = Locator::XPath(&format!(
        "//main//input[@role='combobox' and (@aria-label='{label}' or @aria-label='{label} (optional)')]"
    ));
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let input = element(client, locator).await;
        match input.is_enabled().await {
            Ok(true) if input.is_displayed().await.unwrap_or(false) => {
                if input.click().await.is_ok() {
                    break;
                }
            }
            _ => {}
        }
        assert!(
            Instant::now() < deadline,
            "combobox {label:?} did not become interactive"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    // The remote-select input owns aria-busy. Reacquire it each poll because
    // Leptos may replace the input while the lookup state changes.
    loop {
        let input = element(client, locator).await;
        if input.attr("aria-busy").await.ok().flatten().as_deref()
            == Some("false")
        {
            if input.send_keys(option).await.is_ok() {
                break;
            }
        }
        assert!(
            Instant::now() < deadline,
            "combobox {label:?} lookup did not finish before typing"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    choose_open_option(client, option).await;
}

pub async fn choose_open_option(client: &Client, option: &str) {
    let locator = Locator::XPath(&format!(
        "//*[@role='option'][contains(normalize-space(.),'{option}')]"
    ));
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(element) = client.find(locator).await
            && element.click().await.is_ok()
        {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "option {option:?} did not become clickable"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

pub async fn submit(client: &Client) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let button =
            element(client, Locator::Css("main button[type='submit']")).await;
        if button.is_enabled().await.unwrap() {
            button.click().await.unwrap();
            return;
        }
        assert!(Instant::now() < deadline, "submit remained disabled");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

pub async fn detail_id(world: &CatalogWebWorld, resource: &str) -> i64 {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let url = world.client().current_url().await.unwrap();
        if url.path().starts_with(&format!("/{resource}/"))
            && let Some(id) = url
                .path()
                .rsplit('/')
                .next()
                .and_then(|id| id.parse::<i64>().ok())
        {
            return id;
        }
        assert!(
            Instant::now() < deadline,
            "expected {resource} detail; got {url}"
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Fixture setup and supporting persistence assertions only; business actions use UI.
pub async fn api(
    world: &CatalogWebWorld,
    method: &str,
    path: &str,
    body: Value,
) -> Value {
    let response = world
        .client()
        .execute_async_versioned(
            r#"
        const [url, method, body, done] = arguments;
        fetch(url, {method, headers:{'Content-Type':'application/json'},
          body: method === 'GET' ? undefined : JSON.stringify(body)})
          .then(async r=>done({status:r.status, body:r.status === 204 ? null : await r.json()}))
          .catch(e=>done({status:0, body:String(e)}));
    "#,
            vec![
                json!(format!("{}{}", world.api_url.trim_end_matches('/'), versioned_path(path))),
                json!(method),
                body,
            ],
        )
        .await
        .expect("fixture API request");
    assert!(
        response["status"]
            .as_u64()
            .is_some_and(|s| (200..300).contains(&s)),
        "{method} {path}: {response}"
    );
    response["body"].clone()
}

fn artifact_slug(value: &str) -> String {
    let slug = value
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() { "unnamed".to_owned() } else { slug }
}

pub async fn save_artifacts(
    world: &CatalogWebWorld,
    feature: &str,
    scenario: &str,
) {
    if let (Ok(directory), Some(client)) =
        (std::env::var("CATALOG_BDD_ARTIFACT_DIR"), &world.client)
    {
        let directory = Path::new(&directory);
        let _ = std::fs::create_dir_all(directory);
        let name = format!(
            "{}--{}--{}",
            artifact_slug(feature),
            artifact_slug(scenario),
            world.token
        );
        if let Ok(bytes) = client.screenshot().await {
            let _ =
                std::fs::write(directory.join(format!("{name}.png")), bytes);
        }
        if let Ok(source) = client.source().await {
            let _ =
                std::fs::write(directory.join(format!("{name}.html")), source);
        }
    }
}

pub fn versioned_path(path: &str) -> String {
    let version = std::env::var("CATALOG_BDD_API_VERSION")
        .unwrap_or_else(|_| "v1".into());
    path.replace("/api/v1/", &format!("/api/{version}/"))
        .replace(r"\/api\/v1\/", &format!(r"\/api\/{version}\/"))
}

// Rewrite script route literals centrally so the same network-interception
// scenarios exercise both backends. WebDriver still executes the real script.
pub trait VersionedScripts {
    async fn execute_versioned(
        &self,
        script: &str,
        args: Vec<Value>,
    ) -> Result<Value, fantoccini::error::CmdError>;
    async fn execute_async_versioned(
        &self,
        script: &str,
        args: Vec<Value>,
    ) -> Result<Value, fantoccini::error::CmdError>;
}
impl VersionedScripts for Client {
    async fn execute_versioned(
        &self,
        script: &str,
        args: Vec<Value>,
    ) -> Result<Value, fantoccini::error::CmdError> {
        self.execute(
            &versioned_path(script),
            args.into_iter().map(versioned_value).collect(),
        )
        .await
    }
    async fn execute_async_versioned(
        &self,
        script: &str,
        args: Vec<Value>,
    ) -> Result<Value, fantoccini::error::CmdError> {
        self.execute_async(
            &versioned_path(script),
            args.into_iter().map(versioned_value).collect(),
        )
        .await
    }
}

fn versioned_value(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(versioned_path(&text)),
        Value::Array(values) => {
            Value::Array(values.into_iter().map(versioned_value).collect())
        }
        Value::Object(values) => Value::Object(
            values
                .into_iter()
                .map(|(key, value)| (key, versioned_value(value)))
                .collect(),
        ),
        other => other,
    }
}
