use super::support::*;
use crate::CatalogWebWorld;
use cucumber::{given, then, when};
use fantoccini::Locator;

#[given("the app is open on Source with the lab API")]
async fn open(world: &mut CatalogWebWorld) {
    open_browser(world, "/source").await;
}

#[then("book chapters and readable source code are displayed")]
async fn book(world: &mut CatalogWebWorld) {
    element(
        world.client(),
        Locator::XPath(
            "//main//h3[normalize-space(.)='Rust Book (24 chapters)']",
        ),
    )
    .await;
    let source = element(world.client(), Locator::Css("main code.block")).await;
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(15);
    while source.text().await.unwrap().len() < 20 {
        assert!(
            std::time::Instant::now() < deadline,
            "source text remained empty"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(
        element(
            world.client(),
            Locator::XPath("//main//button[contains(normalize-space(.),'Run all 24 chapters')]")
        )
        .await
        .is_enabled()
        .await
        .unwrap()
    );
}

#[when("I select the ownership source sample")]
async fn select(world: &mut CatalogWebWorld) {
    click(world.client(), "01_ownership.rs").await;
}

#[then("the ownership file is displayed without executing it")]
async fn ownership(world: &mut CatalogWebWorld) {
    wait_for_text(world.client(), "src/playground/01_ownership.rs").await;
    let source = element(world.client(), Locator::Css("main code.block")).await;
    let deadline =
        std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        let text = source.text().await.unwrap();
        if text.contains("fn") && text.contains("main") {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "ownership source did not load"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(
        world
            .client()
            .find_all(Locator::Css("main [role='alert']"))
            .await
            .unwrap()
            .is_empty()
    );
}

#[given("the API does not expose learning routes")]
async fn no_lab(world: &mut CatalogWebWorld) {
    open_browser(world, "/categories").await;
    world.client().execute_versioned(r#"
        const original=window.fetch;
        window.fetch=(input, options)=>{
            const url=new URL(typeof input==='string'?input:input.url,location.href);
            if (url.pathname === '/api/v1/learning/chapters') {
                const body = {
                    error: {code: 'route_not_found', message: 'Route not found'},
                };
                return Promise.resolve(new Response(JSON.stringify(body), {
                    status: 404,
                    headers: {'Content-Type': 'application/json'},
                }));
            }
            return original(input,options);
        };
    "#,vec![]).await.unwrap();
}

#[when("I open Source through the sidebar")]
async fn sidebar(world: &mut CatalogWebWorld) {
    element(world.client(), Locator::Css("a[href='/source']"))
        .await
        .click()
        .await
        .unwrap();
}

#[then(
    "static source is readable and book execution is disabled with an explanation"
)]
async fn available(world: &mut CatalogWebWorld) {
    wait_for_text(
        world.client(),
        "This API does not provide Rust Book chapters.",
    )
    .await;
    ownership(world).await;
    assert!(
        !element(
            world.client(),
            Locator::XPath("//main//button[contains(normalize-space(.),'Run all 24 chapters')]")
        )
        .await
        .is_enabled()
        .await
        .unwrap()
    );
    assert!(
        world
            .client()
            .find_all(Locator::Css("[role='alert']"))
            .await
            .unwrap()
            .is_empty()
    );
}
