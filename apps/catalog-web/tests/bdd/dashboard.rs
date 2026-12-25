use super::support::*;
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;
use serde_json::json;

async fn metric(world: &CatalogWebWorld, value: i64) {
    // The stock tooltip, product bar value, and warehouse tile cover three keyed chart renderers.
    element(
        world.client(),
        Locator::Css(&format!("main article [title='BDD stock: {value}']")),
    )
    .await;
    for index in [2, 3] {
        let expected = value.to_string();
        let deadline =
            std::time::Instant::now() + std::time::Duration::from_secs(20);
        loop {
            let text = element(
                world.client(),
                Locator::Css(&format!("main article:nth-child({index})")),
            )
            .await
            .text()
            .await
            .unwrap();
            if text.split_whitespace().any(|part| part == expected) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "chart {index} did not display {value}: {text}"
            );
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    }
}

async fn setup(world: &mut CatalogWebWorld, initial_failure: bool) {
    open_browser(world, "/products").await;
    world.client().execute_versioned(r#"
      window.__bddFetch = window.fetch;
      window.__summaryRequests = 0;
      window.__otherReads = [];
      window.__summaryValue = 2;
      window.__summaryDelay = 0;
      window.__summaryFail = arguments[0];
      window.fetch = (input, options) => {
        const url = new URL(typeof input === 'string' ? input : input.url, location.href);
        if (url.pathname === '/api/v1/dashboard/summary') {
          window.__summaryRequests++;
          const value = window.__summaryValue;
          const fail = window.__summaryFail;
          return new Promise(resolve => setTimeout(() => resolve(new Response(JSON.stringify(fail
            ? {error:{code:'unavailable',message:'BDD summary unavailable'}}
            : {orders:[
                {label:'cancelled',value:value ? 1 : 0},
                {label:'confirmed',value:value ? 1 : 0},
                {label:'draft',value}
              ],products:[{label:'active',value}],warehouses:[{label:'active',value}],stock:[{label:'BDD stock',value}]}),
            {status:fail?503:200,headers:{'Content-Type':'application/json'}})),window.__summaryDelay));
        }
        // Count dashboard reads only. Products can start its initial debounced
        // lookup before the header link navigates away; disposal is tested separately.
        if (url.pathname.startsWith('/api/v1/') && location.pathname === '/') window.__otherReads.push(url.pathname);
        return window.__bddFetch(input, options);
      };
    "#,vec![json!(initial_failure)]).await.unwrap();
    element(world.client(), Locator::Css("header a[href='/']"))
        .await
        .click()
        .await
        .unwrap();
}

#[given("the dashboard displays a controlled successful summary")]
async fn initial(world: &mut CatalogWebWorld) {
    setup(world, false).await;
    metric(world, 2).await;
}

#[then("the order lifecycle chart colors match each status")]
async fn order_chart_colors(world: &mut CatalogWebWorld) {
    let style = world
        .client()
        .execute_versioned(
            "return document.querySelector('main article [style*=\"conic-gradient\"]')?.getAttribute('style') || ''",
            vec![],
        )
        .await
        .unwrap();
    let style = style.as_str().unwrap();
    let cancelled = style.find("#f43f5e").expect("cancelled should be rose");
    let confirmed = style.find("#10b981").expect("confirmed should be emerald");
    let draft = style.find("#f59e0b").expect("draft should be amber");
    assert!(
        cancelled < confirmed && confirmed < draft,
        "chart colors should follow status row order: {style}"
    );
}

#[when("I refresh to a delayed summary with the same metric labels")]
async fn delayed(world: &mut CatalogWebWorld) {
    world
        .client()
        .execute_versioned(
            "window.__summaryValue=7;window.__summaryDelay=1500",
            vec![],
        )
        .await
        .unwrap();
    click(world.client(), "Refresh").await;
}

#[then("the previous metrics remain visible until the new values arrive")]
async fn retained(world: &mut CatalogWebWorld) {
    metric(world, 2).await;
    metric(world, 7).await;
}

#[when("the next summary request fails")]
async fn fail(world: &mut CatalogWebWorld) {
    world
        .client()
        .execute_versioned(
            "window.__summaryFail=true;window.__summaryDelay=0",
            vec![],
        )
        .await
        .unwrap();
    click(world.client(), "Refresh").await;
}

#[then(
    "the dashboard reports the failure and keeps the last successful metrics"
)]
async fn failure_visible(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), "BDD summary unavailable").await;
    metric(world, 7).await;
}

#[when("I refresh the summary again successfully")]
async fn retry(world: &mut CatalogWebWorld) {
    world
        .client()
        .execute_versioned(
            "window.__summaryFail=false;window.__summaryValue=9",
            vec![],
        )
        .await
        .unwrap();
    click(world.client(), "Refresh").await;
}

#[then("the dashboard recovers with one summary request per refresh")]
async fn recovered(world: &mut CatalogWebWorld) {
    metric(world, 9).await;
    let counts = world
        .client()
        .execute_versioned(
            "return {summary:window.__summaryRequests,other:window.__otherReads}",
            vec![],
        )
        .await
        .unwrap();
    assert_eq!(counts["summary"], json!(4));
    assert_eq!(counts["other"], json!([]));
    assert!(
        world
            .client()
            .find_all(Locator::Css("main [role='alert']"))
            .await
            .unwrap()
            .is_empty()
    );
}

#[given("the dashboard summary is unavailable on its first read")]
async fn initially_unavailable(world: &mut CatalogWebWorld) {
    setup(world, true).await;
    wait_for_text(world.client(), "BDD summary unavailable").await;
    assert!(
        !element(world.client(), Locator::Css("main"))
            .await
            .text()
            .await
            .unwrap()
            .contains("No data available yet")
    );
}

#[when("I retry the initial summary and the server returns zero values")]
async fn zero_retry(world: &mut CatalogWebWorld) {
    world
        .client()
        .execute_versioned(
            "window.__summaryFail=false;window.__summaryValue=0",
            vec![],
        )
        .await
        .unwrap();
    click(world.client(), "Refresh").await;
}

#[then("the dashboard displays real zero metrics and clears the failure")]
async fn zero_visible(world: &mut CatalogWebWorld) {
    metric(world, 0).await;
    assert!(
        world
            .client()
            .find_all(Locator::Css("main [role=alert]"))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        world
            .client()
            .execute_versioned("return window.__summaryRequests", vec![])
            .await
            .unwrap(),
        json!(2)
    );
}
