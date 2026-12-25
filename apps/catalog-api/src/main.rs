//! Start enabled API versions and close all pools on shutdown.
mod logging;
#[path = "bin/support.rs"]
mod support;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    support::load_environment();
    let _log_guard = support::initialize_logging("log-api").await?;
    let app = catalog_api::runtime::initialize().await?;
    let result = async {
        let listener =
            tokio::net::TcpListener::bind(std::env::var("BIND_ADDR")?).await?;
        catalog_api::server::serve(
            listener,
            app.router.clone(),
            support::shutdown_signal(),
        )
        .await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    app.close().await;
    result
}
