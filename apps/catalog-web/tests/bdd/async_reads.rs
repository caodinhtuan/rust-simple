use super::{fixtures, support::*};
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::{Client, Locator};
use serde_json::json;
use std::time::{Duration, Instant};

const COMBOBOX_CLOSES_AFTER_SELECTION: &str = r#"
  return document.activeElement?.getAttribute('role') === 'combobox'
    && document.activeElement.getAttribute('aria-expanded') === 'false'
"#;

const FOCUS_MOVES_TO_BRAND_FIELD: &str = r#"
  return document.activeElement?.closest('label')?.textContent.trim().startsWith('Brand')
"#;

const CACHED_LABEL_REQUEST_COUNT_IS_UNCHANGED: &str = r#"
  return window.__labelReads.length === window.__initialLabelReads
    && window.__initialLabelReads > 0
"#;

const PUSH_ROUTE_AND_NOTIFY_ROUTER: &str = r#"
  history.pushState(null, '', arguments[0]);
  window.dispatchEvent(new PopStateEvent('popstate'))
"#;

const NO_PAGE_LEVEL_ERROR_TOASTS: &str = r#"
  return [...document.querySelectorAll('[role=alert]')]
    .filter(alert => !alert.closest('main'))
    .length
"#;

async fn until(client: &Client, expression: &str) {
    let deadline = Instant::now() + Duration::from_secs(22);
    loop {
        if client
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

async fn navigate(world: &CatalogWebWorld, resource: &str) {
    element(
        world.client(),
        Locator::Css(&format!("nav a[href='/{resource}']")),
    )
    .await
    .click()
    .await
    .unwrap();
}

async fn category_input(world: &CatalogWebWorld, query: &str) {
    let input = element(
        world.client(),
        Locator::XPath(
            "//main//label[starts-with(normalize-space(.),'Category')]//input",
        ),
    )
    .await;
    input.click().await.unwrap();
    replace_input(&input, query).await;
}

async fn no_error_toasts(world: &CatalogWebWorld) {
    assert_eq!(
        world
            .client()
            .execute_versioned(NO_PAGE_LEVEL_ERROR_TOASTS, vec![])
            .await
            .unwrap(),
        json!(0)
    );
}

#[given("a product form with controlled category search is open")]
async fn lookup(world: &mut CatalogWebWorld) {
    open_browser(world, "/products").await;
    fixtures::catalog(world).await;
    go(world, "/products/new").await;
    world.client().execute_versioned(r#"
      const [oldId,newId,oldLabel,newLabel]=arguments;
      const original=window.fetch;
      window.__lookupFailures=0;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        if(url.pathname==='/api/v1/lookups/categories' && !url.searchParams.has('ids')) {
          const q=url.searchParams.get('q');
          const response = (id, label) => new Response(
            JSON.stringify({
              data: id ? [{id, label}] : [],
              pagination: {total: id ? 1 : 0},
            }),
            {headers: {'Content-Type': 'application/json'}}
          );
          if(q==='bdd-slow') return new Promise(resolve=>{
            window.__slowStarted=true;
            (options?.signal||input.signal).addEventListener('abort',()=>{window.__slowAborted=true;},{once:true});
            window.__finishSlow=()=>{resolve(response(oldId,oldLabel));window.__slowFinished=true;};
          });
          if(q==='bdd-fast') return Promise.resolve(response(newId,newLabel));
          if(q==='bdd-error') {
            if(window.__lookupFailures++===0) return Promise.reject(new TypeError('BDD lookup network failure'));
            return Promise.resolve(response(oldId,oldLabel));
          }
          if(q==='bdd-empty') return Promise.resolve(response(null,''));
        }
        return original(input,options);
      };
    "#,
        vec![
            json!(world.fixtures.category),
            json!(world.fixtures.other_category),
            json!(world.name("category")),
            json!(world.name("other-category")),
        ],
    )
    .await
    .unwrap();
}

#[when("a slower category search finishes after my newer search")]
async fn race(world: &mut CatalogWebWorld) {
    category_input(world, "bdd-slow").await;
    until(world.client(), "window.__slowStarted").await;
    let text = element(world.client(), Locator::Css("[role=listbox]"))
        .await
        .text()
        .await
        .unwrap();
    assert!(!text.contains("No matching records"));
    category_input(world, "bdd-fast").await;
    element(
        world.client(),
        Locator::XPath(&format!(
            "//*[@role='option'][contains(.,'{}')]",
            world.name("other-category")
        )),
    )
    .await;
    world
        .client()
        .execute_versioned("window.__finishSlow()", vec![])
        .await
        .unwrap();
    until(world.client(), "window.__slowFinished").await;
    until(world.client(), "window.__slowAborted").await;
    tokio::time::sleep(Duration::from_millis(250)).await;
}

#[then("only the newest category option is displayed")]
async fn latest(world: &mut CatalogWebWorld) {
    let text = element(world.client(), Locator::Css("[role=listbox]"))
        .await
        .text()
        .await
        .unwrap();
    assert!(text.contains(&world.name("other-category")));
    assert!(!text.contains(&world.name("category")));
}

#[when("category lookup fails and I retry it")]
async fn retry_lookup(world: &mut CatalogWebWorld) {
    category_input(world, "bdd-error").await;
    let error = element(
        world.client(),
        Locator::XPath("//main//*[@role='alert'][contains(.,'BDD lookup network failure')]"),
    )
    .await;
    assert!(
        !element(world.client(), Locator::Css("[role=listbox]"))
            .await
            .text()
            .await
            .unwrap()
            .contains("No matching records")
    );
    error
        .find(Locator::Css("button"))
        .await
        .unwrap()
        .click()
        .await
        .unwrap();
    element(
        world.client(),
        Locator::XPath(&format!(
            "//*[@role='option'][contains(.,'{}')]",
            world.name("category")
        )),
    )
    .await;
    no_error_toasts(world).await;
}

#[then(
    "lookup recovers and a successful empty search has valid keyboard state"
)]
async fn empty_keyboard(world: &mut CatalogWebWorld) {
    category_input(world, "bdd-empty").await;
    until(world.client(),"[...document.querySelectorAll('[role=listbox]')].some(e=>e.textContent.includes('No matching records'))").await;
    let input = element(
        world.client(),
        Locator::Css("main input[role=combobox][aria-expanded=true]"),
    )
    .await;
    input.send_keys("\u{e015}").await.unwrap();
    assert!(input.attr("aria-activedescendant").await.unwrap().is_none());
    category_input(world, "bdd-fast").await;
    element(
        world.client(),
        Locator::XPath(&format!(
            "//*[@role='option'][contains(.,'{}')]",
            world.name("other-category")
        )),
    )
    .await;
    let input = element(
        world.client(),
        Locator::Css("main input[role=combobox][aria-expanded=true]"),
    )
    .await;
    input.send_keys("\u{e015}\u{e007}").await.unwrap();
    until(
        world.client(),
        &format!(
            "[...document.querySelectorAll('main input[role=combobox]')].some(e=>e.value==={})",
            json!(world.name("other-category"))
        ),
    )
    .await;
    assert_eq!(
        world
            .client()
            .execute_versioned(COMBOBOX_CLOSES_AFTER_SELECTION, vec![])
            .await
            .unwrap(),
        json!(true)
    );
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
            .execute_versioned(FOCUS_MOVES_TO_BRAND_FIELD, vec![])
            .await
            .unwrap(),
        json!(true)
    );
}

async fn hold_category_list(world: &mut CatalogWebWorld, abort: bool) {
    open_browser(world, "/brands").await;
    world.saved_id = api(
        world,
        "POST",
        "/api/v1/categories",
        json!({"name":world.name("held-category")}),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    world.client().execute_versioned(r#"
      const [abort]=arguments;
      window.__originalFetch=window.fetch;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        if(url.pathname==='/api/v1/categories') return new Promise((resolve,reject)=>{
          window.__heldStarted=true;
          window.__failHeld=()=>{
            const body={error:{code:'unavailable',message:'BDD obsolete category failure'}};
            resolve(new Response(JSON.stringify(body),{
              status:503,
              headers:{'Content-Type':'application/json'},
            }));
            window.__heldFinished=true;
          };
          (options?.signal||input.signal).addEventListener('abort',()=>{
            window.__heldAborted=true;
            if(abort) reject(new DOMException('BDD abort','AbortError'));
          },{once:true});
        });
        return window.__originalFetch(input,options);
      };
    "#,vec![json!(abort)]).await.unwrap();
    navigate(world, "categories").await;
    until(world.client(), "window.__heldStarted").await;
}

#[given("a category list request is held until I leave the route")]
async fn held(world: &mut CatalogWebWorld) {
    hold_category_list(world, false).await;
}

#[when("I navigate away and the held request fails")]
async fn leave(world: &mut CatalogWebWorld) {
    navigate(world, "brands").await;
    until(world.client(), "window.__heldAborted").await;
    world
        .client()
        .execute_versioned("window.__failHeld()", vec![])
        .await
        .unwrap();
    until(world.client(), "window.__heldFinished").await;
    tokio::time::sleep(Duration::from_millis(250)).await;
}

#[then("the new page has no stale error notification")]
async fn no_stale(world: &mut CatalogWebWorld) {
    assert_eq!(
        world.client().current_url().await.unwrap().path(),
        "/brands"
    );
    no_error_toasts(world).await;
    assert!(
        !element(world.client(), Locator::Css("main"))
            .await
            .text()
            .await
            .unwrap()
            .contains("BDD obsolete category failure")
    );
}

#[given("a category list read stalls until its abort signal fires")]
async fn stall(world: &mut CatalogWebWorld) {
    hold_category_list(world, true).await;
}

#[then("the list shows a timeout instead of an empty result")]
async fn timeout(world: &mut CatalogWebWorld) {
    element(
        world.client(),
        Locator::XPath(
            "//main//*[@role='alert'][contains(.,'Request timed out')]",
        ),
    )
    .await;
    assert!(
        !element(world.client(), Locator::Css("main"))
            .await
            .text()
            .await
            .unwrap()
            .contains("No records")
    );
    no_error_toasts(world).await;
}

#[when("I retry the category list read")]
async fn retry_read(world: &mut CatalogWebWorld) {
    world
        .client()
        .execute_versioned("window.fetch=window.__originalFetch", vec![])
        .await
        .unwrap();
    click(world.client(), "Retry").await;
}

#[then("the category list recovers without a duplicate error toast")]
async fn recovered(world: &mut CatalogWebWorld) {
    let search =
        element(world.client(), Locator::Css("main input[type='search']"))
            .await;
    search
        .send_keys(&world.name("held-category"))
        .await
        .unwrap();
    wait_for_text(world.client(), &world.name("held-category")).await;
    assert!(
        world
            .client()
            .find_all(Locator::Css("main [role=alert]"))
            .await
            .unwrap()
            .is_empty()
    );
    no_error_toasts(world).await;
}

async fn open_product_editor(world: &CatalogWebWorld) {
    navigate(world, "products").await;
    wait_for_text(world.client(), &world.name("cache-product")).await;
    element(
        world.client(),
        Locator::XPath(&format!(
            "//main//tr[contains(.,'{}')]//button",
            world.name("cache-product")
        )),
    )
    .await
    .click()
    .await
    .unwrap();
    wait_for_text(world.client(), &world.name("cache-product")).await;
    click(world.client(), "Edit").await;
    until(
        world.client(),
        "document.querySelector('main button[type=submit]')?.disabled===false",
    )
    .await;
}

async fn brand_label(world: &CatalogWebWorld, name: &str) {
    let expected_name = json!(name);
    until(
        world.client(),
        &format!(
            r#"
                [...document.querySelectorAll('main label')].some(label =>
                    label.textContent.trim().startsWith('Brand')
                    && label.querySelector('input')?.value === {expected_name}
                )
            "#
        ),
    )
    .await;
}

#[given("a product and brand exist for lookup cache verification")]
async fn cache_fixture(world: &mut CatalogWebWorld) {
    open_browser(world, "/brands").await;
    fixtures::catalog(world).await;
    world.saved_id = fixtures::product(
        world,
        "cache-product",
        world.fixtures.category,
        "active",
    )
    .await;
    world.client().execute_versioned(r#"
      const original=window.fetch;
      window.__labelReads=[];
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        if (url.pathname.startsWith('/api/v1/lookups/') && url.searchParams.has('ids')) {
          window.__labelReads.push(url.pathname + '?' + url.searchParams);
        }
        return original(input,options);
      };
    "#,vec![]).await.unwrap();
    navigate(world, "products").await;
    wait_for_text(world.client(), &world.name("cache-product")).await;
    assert_eq!(
        world
            .client()
            .execute_versioned("return window.__labelReads.length", vec![])
            .await
            .unwrap(),
        json!(0),
        "list must not hydrate foreign keys absent from its visible columns"
    );
    open_product_editor(world).await;
    brand_label(world, &world.name("brand")).await;
    world
        .client()
        .execute_versioned(
            "window.__initialLabelReads=window.__labelReads.length",
            vec![],
        )
        .await
        .unwrap();
}

#[when("I revisit the product editor within the same browser app")]
async fn revisit(world: &mut CatalogWebWorld) {
    navigate(world, "categories").await;
    element(world.client(), Locator::Css("main h1")).await;
    open_product_editor(world).await;
    brand_label(world, &world.name("brand")).await;
}

#[then("cached relationship labels avoid repeated lookup reads")]
async fn cached(world: &mut CatalogWebWorld) {
    assert_eq!(
        world
            .client()
            .execute_versioned(CACHED_LABEL_REQUEST_COUNT_IS_UNCHANGED, vec![])
            .await
            .unwrap(),
        json!(true)
    );
}

#[when("I rename the referenced brand through its edit form")]
async fn rename(world: &mut CatalogWebWorld) {
    navigate(world, "brands").await;
    element(
        world.client(),
        Locator::XPath(&format!(
            "//main//tr[contains(.,'{}')]//button",
            world.name("brand")
        )),
    )
    .await
    .click()
    .await
    .unwrap();
    wait_for_text(world.client(), &world.name("brand")).await;
    click(world.client(), "Edit").await;
    fill(world.client(), "name", &world.name("renamed-brand")).await;
    submit(world.client()).await;
    detail_id(world, "brands").await;
    wait_for_text(world.client(), &world.name("renamed-brand")).await;
    open_product_editor(world).await;
}

#[then(
    "the product editor displays the new brand name and reloads its invalidated lookup"
)]
async fn invalidated(world: &mut CatalogWebWorld) {
    brand_label(world, &world.name("renamed-brand")).await;
    assert_eq!(
        world
            .client()
            .execute_versioned(
                "return window.__labelReads.length>window.__initialLabelReads",
                vec![]
            )
            .await
            .unwrap(),
        json!(true)
    );
}

#[when("a referenced label read fails once after the next save")]
async fn fail_labels(world: &mut CatalogWebWorld) {
    navigate(world, "brands").await;
    element(
        world.client(),
        Locator::XPath(&format!(
            "//main//tr[contains(.,'{}')]//button",
            world.name("renamed-brand")
        )),
    )
    .await
    .click()
    .await
    .unwrap();
    wait_for_text(world.client(), &world.name("renamed-brand")).await;
    click(world.client(), "Edit").await;
    fill(world.client(), "name", &world.name("recovered-brand")).await;
    submit(world.client()).await;
    detail_id(world, "brands").await;
    wait_for_text(world.client(), &world.name("recovered-brand")).await;
    world.client().execute_versioned(r#"
      const original=window.fetch;
      window.__failedLabelReads=0;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        if (url.pathname === '/api/v1/lookups/brands'
            && url.searchParams.has('ids')
            && window.__failedLabelReads++ === 0) {
          const body={error:{code:'unavailable',message:'BDD relationship label unavailable'}};
          return Promise.resolve(new Response(JSON.stringify(body),{
            status:503,
            headers:{'Content-Type':'application/json'},
          }));
        }
        return original(input,options);
      };
    "#,vec![]).await.unwrap();
    open_product_editor(world).await;
    element(
        world.client(),
        Locator::XPath(
            "//main//*[@role='alert'][contains(.,'BDD relationship label unavailable')]",
        ),
    )
    .await;
    no_error_toasts(world).await;
}

#[then("Retry fetches the label again and displays its recovered name")]
async fn recover_labels(world: &mut CatalogWebWorld) {
    click(world.client(), "Retry").await;
    brand_label(world, &world.name("recovered-brand")).await;
    assert_eq!(
        world
            .client()
            .execute_versioned("return window.__failedLabelReads", vec![])
            .await
            .unwrap(),
        json!(2)
    );
    assert!(
        world
            .client()
            .find_all(Locator::Css("main [role=alert]"))
            .await
            .unwrap()
            .is_empty()
    );
}

#[given("a selected category is missing from its hydration response")]
async fn missing_selection(world: &mut CatalogWebWorld) {
    open_browser(world, "/products").await;
    fixtures::catalog(world).await;
    world.saved_id = fixtures::product(
        world,
        "missing-label",
        world.fixtures.category,
        "active",
    )
    .await;
    go(world, &format!("/products/{}", world.saved_id)).await;
    wait_for_text(world.client(), &world.name("missing-label")).await;
    world.client().execute_versioned(r#"
      const [missingId]=arguments;
      const original=window.fetch;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        if (url.pathname === '/api/v1/lookups/categories'
            && url.searchParams.get('ids') === String(missingId)) {
          const body = {data: [], pagination: {total: 0}};
          return Promise.resolve(new Response(JSON.stringify(body), {
            headers: {'Content-Type': 'application/json'},
          }));
        }
        return original(input,options);
      };
    "#,vec![json!(world.fixtures.category)]).await.unwrap();
    click(world.client(), "Edit").await;
}

#[then(
    "the form explains the missing selection and allows choosing another category"
)]
async fn choose_other(world: &mut CatalogWebWorld) {
    element(
        world.client(),
        Locator::XPath(
            "//main//*[@role='alert'][contains(.,'The selected record is unavailable')]",
        ),
    )
    .await;
    until(
        world.client(),
        "document.querySelector('[data-testid=field-name]')?.disabled===false",
    )
    .await;
    choose(world.client(), "Category", &world.name("other-category")).await;
    assert!(
        world
            .client()
            .find_all(Locator::Css("main [role=alert]"))
            .await
            .unwrap()
            .is_empty()
    );
}

#[given("an edit form fails its initial record and then tag read")]
async fn fail_edit(world: &mut CatalogWebWorld) {
    open_browser(world, "/products").await;
    fixtures::catalog(world).await;
    world.saved_id = fixtures::product(
        world,
        "guarded-edit",
        world.fixtures.category,
        "active",
    )
    .await;
    api(
        world,
        "PUT",
        &format!("/api/v1/products/{}/tags", world.saved_id),
        json!({"tag_ids":[world.fixtures.tag]}),
    )
    .await;
    go(world, &format!("/products/{}", world.saved_id)).await;
    wait_for_text(world.client(), &world.name("guarded-edit")).await;
    world.client().execute_versioned(r#"
      const [path]=arguments;
      const original=window.fetch;
      window.__recordAttempts=0; window.__tagAttempts=0;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        const method=options?.method||input.method||'GET';
        if (method === 'GET'
            && ((url.pathname === path && window.__recordAttempts++ === 0)
                || (url.pathname === path + '/tags' && window.__tagAttempts++ === 0))) {
          const body={error:{code:'unavailable',message:'BDD initial edit unavailable'}};
          return Promise.resolve(new Response(JSON.stringify(body),{
            status:503,
            headers:{'Content-Type':'application/json'},
          }));
        }
        return original(input,options);
      };
    "#,vec![json!(format!("/api/v1/products/{}",world.saved_id))]).await.unwrap();
    click(world.client(), "Edit").await;
    element(
        world.client(),
        Locator::XPath("//main//*[@role='alert'][contains(.,'BDD initial edit unavailable')]"),
    )
    .await;
}

#[then("saving is blocked until both reads recover through Retry")]
async fn safe_edit(world: &mut CatalogWebWorld) {
    assert!(
        !element(world.client(), Locator::Css("main button[type=submit]"))
            .await
            .is_enabled()
            .await
            .unwrap()
    );
    assert!(
        !element(world.client(), Locator::Css("[data-testid=field-name]"))
            .await
            .is_enabled()
            .await
            .unwrap()
    );
    click(world.client(), "Retry").await;
    let tag_error = element(
        world.client(),
        Locator::Css(
            "section[aria-labelledby='product-tags-heading'] [role=alert]",
        ),
    )
    .await;
    assert!(
        !element(world.client(), Locator::Css("main button[type=submit]"))
            .await
            .is_enabled()
            .await
            .unwrap()
    );
    tag_error
        .find(Locator::Css("button"))
        .await
        .unwrap()
        .click()
        .await
        .unwrap();
    until(
        world.client(),
        "document.querySelector('main button[type=submit]')?.disabled===false",
    )
    .await;
    assert!(
        world
            .client()
            .find_all(Locator::Css("main [role=alert]"))
            .await
            .unwrap()
            .is_empty()
    );
    fill(world.client(), "name", &world.name("guarded-edit-saved")).await;
    submit(world.client()).await;
    detail_id(world, "products").await;
    wait_for_text(world.client(), &world.name("guarded-edit-saved")).await;
    let tags = api(
        world,
        "GET",
        &format!("/api/v1/products/{}/tags", world.saved_id),
        json!(null),
    )
    .await;
    assert_eq!(tags[0]["id"], world.fixtures.tag);
}

async fn history_path(world: &CatalogWebWorld, path: &str) {
    world
        .client()
        .execute_versioned(PUSH_ROUTE_AND_NOTIFY_ROUTER, vec![json!(path)])
        .await
        .unwrap();
}

#[given(expr = "a {string} read is pending when its route becomes invalid")]
async fn invalid_pending(world: &mut CatalogWebWorld, screen: String) {
    open_browser(world, "/brands").await;
    let (path, invalid) = if screen == "address list" {
        world.saved_id = api(
            world,
            "POST",
            "/api/v1/customers",
            json!({
                "full_name": world.name("owner"),
                "email": format!("{}@example.test", world.token),
                "status": "active",
            }),
        )
        .await["id"]
            .as_i64()
            .unwrap();
        (
            format!("/customers/{}/addresses", world.saved_id),
            "/customers/invalid/addresses".to_string(),
        )
    } else {
        world.saved_id = api(
            world,
            "POST",
            "/api/v1/categories",
            json!({"name":world.name("invalid-route")}),
        )
        .await["id"]
            .as_i64()
            .unwrap();
        let suffix = if screen == "edit" { "/edit" } else { "" };
        (
            format!("/categories/{}{suffix}", world.saved_id),
            format!("/categories/invalid{suffix}"),
        )
    };
    let api_path = if screen == "address list" {
        format!("/api/v1/customers/{}/addresses", world.saved_id)
    } else {
        format!("/api/v1/categories/{}", world.saved_id)
    };
    world.client().execute_versioned(r#"
      const [path]=arguments; const original=window.fetch;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        if(url.pathname===path) return new Promise(resolve=>{
          window.__invalidStarted=true;
          window.__finishInvalid=()=>{
            const body={error:{code:'unavailable',message:'BDD stale route response'}};
            resolve(new Response(JSON.stringify(body),{
              status:503,
              headers:{'Content-Type':'application/json'},
            }));
            window.__invalidFinished=true;
          };
        });
        return original(input,options);
      };
    "#,vec![json!(api_path)]).await.unwrap();
    history_path(world, &path).await;
    until(world.client(), "window.__invalidStarted").await;
    history_path(world, &invalid).await;
    element(world.client(), Locator::Css("main [role=alert]")).await;
    world
        .client()
        .execute_versioned("window.__finishInvalid()", vec![])
        .await
        .unwrap();
    until(world.client(), "window.__invalidFinished").await;
    tokio::time::sleep(Duration::from_millis(250)).await;
}

#[then(
    expr = "the invalid {string} route has no stale data or endless loading"
)]
async fn invalid_clean(world: &mut CatalogWebWorld, screen: String) {
    assert!(
        !world.client().title().await.unwrap().contains("invalid"),
        "invalid route identifier must not appear in the browser title"
    );
    let text = element(world.client(), Locator::Css("main"))
        .await
        .text()
        .await
        .unwrap();
    assert!(!text.contains("BDD stale route response"));
    assert!(!text.contains("Loading"));
    assert!(
        world
            .client()
            .find_all(Locator::Css("main dl, main tbody tr"))
            .await
            .unwrap()
            .is_empty()
    );
    if screen == "edit" {
        assert!(
            !element(world.client(), Locator::Css("main button[type=submit]"))
                .await
                .is_enabled()
                .await
                .unwrap()
        );
    }
    no_error_toasts(world).await;
}

#[given("two customers have distinct address lookup pages")]
async fn owners(world: &mut CatalogWebWorld) {
    open_browser(world, "/orders").await;
    world.fixtures.customer = api(
        world,
        "POST",
        "/api/v1/customers",
        json!({
            "full_name": world.name("owner-a"),
            "email": format!("a-{}@example.test", world.token),
            "status": "active",
        }),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    world.saved_id = api(
        world,
        "POST",
        "/api/v1/customers",
        json!({
            "full_name": world.name("owner-b"),
            "email": format!("b-{}@example.test", world.token),
            "status": "active",
        }),
    )
    .await["id"]
        .as_i64()
        .unwrap();
    let new_address = api(
        world,
        "POST",
        &format!("/api/v1/customers/{}/addresses", world.saved_id),
        json!({
            "recipient_name": world.name("owner-b"),
            "phone": "0901234567",
            "address_line": world.name("new-owner-street"),
            "city": "Da Nang",
        }),
    )
    .await;
    let new_address_id = new_address["id"].as_i64().unwrap();
    go(world, "/orders/new").await;
    world.client().execute_versioned(r#"
      const [ownerA,ownerB,newAddressId,newAddressLabel]=arguments;const original=window.fetch;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        if(url.pathname==='/api/v1/lookups/addresses') {
          const owner=url.searchParams.get('customer_id');const page=Number(url.searchParams.get('page')||1);
          if(owner===String(ownerA)) {
            const start=(page-1)*20+1;const end=Math.min(page*20,21);
            const data=Array.from({length:Math.max(0,end-start+1)},(_,i)=>({id:10000+start+i,label:'Old owner address '+(start+i)}));
            const body = {data, pagination: {total: 21}};
            return Promise.resolve(new Response(JSON.stringify(body), {
              headers: {'Content-Type': 'application/json'},
            }));
          }
          if(owner===String(ownerB)) {
            window.__newOwnerAddressPage=page;
            const data=page===1?[{id:newAddressId,label:newAddressLabel}]:[];
            const body = {data, pagination: {total: 1}};
            return Promise.resolve(new Response(JSON.stringify(body), {
              headers: {'Content-Type': 'application/json'},
            }));
          }
        }
        return original(input,options);
      };
    "#,
        vec![
            json!(world.fixtures.customer),
            json!(world.saved_id),
            json!(new_address_id),
            json!(world.name("new-owner-street")),
        ],
    )
    .await
    .unwrap();
    choose(world.client(), "Customer", &world.name("owner-a")).await;
}

#[when("I load a later address page and switch the order customer")]
async fn switch_owner(world: &mut CatalogWebWorld) {
    until(
        world.client(),
        &format!(
            "document.querySelector('main input[aria-label=\"Customer\"]')?.value==={}",
            json!(world.name("owner-a"))
        ),
    )
    .await;
    element(
        world.client(),
        Locator::Css("main input[aria-label='Delivery address']"),
    )
    .await
    .click()
    .await
    .unwrap();
    until(
        world.client(),
        "document.querySelector('main input[aria-label=\"Delivery address\"]')?.getAttribute('aria-busy') === 'false'",
    )
    .await;
    until(world.client(),"[...document.querySelectorAll('main button')].some(b=>b.textContent.trim()==='Load more'&&!b.disabled)").await;
    element(
        world.client(),
        Locator::XPath("//button[normalize-space(.)='Load more']"),
    )
    .await
    .click()
    .await
    .unwrap();
    element(
        world.client(),
        Locator::XPath(
            "//*[@role='option'][contains(.,'Old owner address 21')]",
        ),
    )
    .await;
    element(
        world.client(),
        Locator::Css("main input[role=combobox][aria-expanded=true]"),
    )
    .await
    .send_keys("\u{e00c}")
    .await
    .unwrap();
    element(world.client(), Locator::Css("main h1"))
        .await
        .click()
        .await
        .unwrap();
    choose(world.client(), "Customer", &world.name("owner-b")).await;
    until(
        world.client(),
        &format!(
            r#"
                document.querySelector('main input[aria-label="Customer"]')?.value === {}
                && document.querySelector('main input[aria-label="Delivery address"]')
                    ?.getAttribute('aria-busy') === 'false'
            "#,
            json!(world.name("owner-b")),
        ),
    )
    .await;
    element(
        world.client(),
        Locator::Css("main input[aria-label='Delivery address']"),
    )
    .await
    .click()
    .await
    .unwrap();
}

#[then("only the new customer addresses are shown starting from page one")]
async fn new_owner(world: &mut CatalogWebWorld) {
    element(
        world.client(),
        Locator::XPath(&format!(
            "//*[@role='option'][contains(.,'{}')]",
            world.name("new-owner-street")
        )),
    )
    .await;
    assert_eq!(
        world
            .client()
            .execute_versioned("return window.__newOwnerAddressPage", vec![])
            .await
            .unwrap(),
        json!(1)
    );
    assert!(
        !element(world.client(), Locator::Css("[role=listbox]"))
            .await
            .text()
            .await
            .unwrap()
            .contains("Old owner address")
    );
}

#[given("an inventory snapshot read fails before any successful load")]
async fn inventory_error(world: &mut CatalogWebWorld) {
    open_browser(world, "/inventory").await;
    fixtures::order(world).await;
    go(world, "/inventory").await;
    choose(world.client(), "Warehouses", &world.name("warehouse")).await;
    world.client().execute_versioned(r#"
      const original=window.fetch;
      window.__inventoryFault=true;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        if(window.__inventoryFault && url.pathname.endsWith('/inventory')) {
          const body = {
            error: {code: 'unavailable', message: 'BDD inventory unavailable'},
          };
          return Promise.resolve(new Response(JSON.stringify(body), {
            status: 503,
            headers: {'Content-Type': 'application/json'},
          }));
        }
        return original(input,options);
      };
    "#,vec![]).await.unwrap();
    click(world.client(), "Load balances & movements").await;
}

#[then("Inventory reports the read failure without empty stock panels")]
async fn inventory_unavailable(world: &mut CatalogWebWorld) {
    element(
        world.client(),
        Locator::XPath(
            "//main//*[@role='alert'][contains(.,'BDD inventory unavailable')]",
        ),
    )
    .await;
    assert!(
        world
            .client()
            .find_all(Locator::Css("main table"))
            .await
            .unwrap()
            .is_empty()
    );
    let text = element(world.client(), Locator::Css("main"))
        .await
        .text()
        .await
        .unwrap();
    assert!(!text.contains("No inventory balances for this warehouse"));
    assert!(!text.contains("No stock movements for this warehouse"));
    no_error_toasts(world).await;
}

#[when("I retry the inventory read successfully")]
async fn inventory_retry(world: &mut CatalogWebWorld) {
    world
        .client()
        .execute_versioned("window.__inventoryFault=false", vec![])
        .await
        .unwrap();
    click(world.client(), "Retry").await;
    until(
        world.client(),
        "document.querySelectorAll('main table tbody tr').length>=2",
    )
    .await;
}

#[then(
    "Inventory displays its snapshot and retains it during a later read failure"
)]
async fn inventory_stale(world: &mut CatalogWebWorld) {
    let quantity = element(
        world.client(),
        Locator::Css("main table tbody tr td:nth-child(2)"),
    )
    .await
    .text()
    .await
    .unwrap();
    assert_eq!(quantity.trim(), "10");
    world
        .client()
        .execute_versioned("window.__inventoryFault=true", vec![])
        .await
        .unwrap();
    click(world.client(), "Load balances & movements").await;
    element(
        world.client(),
        Locator::XPath(
            "//main//*[@role='alert'][contains(.,'BDD inventory unavailable')]",
        ),
    )
    .await;
    assert_eq!(
        element(
            world.client(),
            Locator::Css("main table tbody tr td:nth-child(2)")
        )
        .await
        .text()
        .await
        .unwrap()
        .trim(),
        "10"
    );
    no_error_toasts(world).await;
}

#[given("a product detail cannot load its referenced brand name")]
async fn related_detail(world: &mut CatalogWebWorld) {
    open_browser(world, "/products").await;
    fixtures::catalog(world).await;
    world.saved_id = fixtures::product(
        world,
        "related-detail",
        world.fixtures.category,
        "active",
    )
    .await;
    go(world, "/products").await;
    wait_for_text(world.client(), &world.name("related-detail")).await;
    world.client().execute_versioned(r#"
      const [path]=arguments;const original=window.fetch;
      window.__relatedFailures=0;
      window.fetch=(input,options)=>{
        const url=new URL(typeof input==='string'?input:input.url,location.href);
        if(url.pathname===path && window.__relatedFailures++===0) {
          const body = {
            error: {
              code: 'unavailable',
              message: 'BDD related detail unavailable',
            },
          };
          return Promise.resolve(new Response(JSON.stringify(body), {
            status: 503,
            headers: {'Content-Type': 'application/json'},
          }));
        }
        return original(input,options);
      };
    "#,vec![json!(format!("/api/v1/brands/{}",world.fixtures.brand))]).await.unwrap();
    element(
        world.client(),
        Locator::XPath(&format!(
            "//main//tr[contains(.,'{}')]//button",
            world.name("related-detail")
        )),
    )
    .await
    .click()
    .await
    .unwrap();
}

#[then("the detail keeps its record and reports the relationship failure")]
async fn related_error(world: &mut CatalogWebWorld) {
    element(
        world.client(),
        Locator::XPath("//main//*[@role='alert'][contains(.,'BDD related detail unavailable')]"),
    )
    .await;
    wait_for_text(world.client(), &world.name("related-detail")).await;
    no_error_toasts(world).await;
}

#[when("I retry the detail relationship read")]
async fn related_retry(world: &mut CatalogWebWorld) {
    click(world.client(), "Retry").await;
}

#[then("the detail displays the brand name and clears the error")]
async fn related_recovered(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), &world.name("brand")).await;
    assert!(
        world
            .client()
            .find_all(Locator::Css("main [role=alert]"))
            .await
            .unwrap()
            .is_empty()
    );
    no_error_toasts(world).await;
}
