//! HTTP route registration, grouped by API resource.

#[cfg(feature = "lab")]
use crate::learning;
use crate::{
    AppError, AppState, api_docs, apply_body_limit, categories, customers,
    health, inventory, named_entities, orders, products, warehouses,
};
use axum::{
    Router,
    extract::MatchedPath,
    http::{Method, header},
    routing::{get, post},
};
use tower_http::{
    cors::CorsLayer,
    trace::{DefaultOnFailure, TraceLayer},
};
use tracing::{Level, info_span};
use utoipa_swagger_ui::SwaggerUi;

/// Build the application router and attach shared state and middleware.
pub fn build(
    pool: sqlx::SqlitePool,
    allowed_origin: impl Into<tower_http::cors::AllowOrigin>,
) -> Router {
    let allowed_origin = allowed_origin.into();
    version_router(pool, allowed_origin.clone())
        .route("/health", get(health))
        .route("/ping", get(crate::ping))
        .merge(
            SwaggerUi::new("/docs")
                .url("/api-docs/openapi.json", api_docs::openapi()),
        )
        .fallback(|| async { AppError::RouteNotFound })
        .method_not_allowed_fallback(method_not_allowed)
        .layer(
            CorsLayer::new()
                .allow_origin(allowed_origin)
                .allow_methods([
                    Method::GET,
                    Method::POST,
                    Method::PUT,
                    Method::PATCH,
                    Method::DELETE,
                ])
                .allow_headers([header::CONTENT_TYPE]),
        )
}

pub fn version_router(
    pool: sqlx::SqlitePool,
    allowed_origin: impl Into<tower_http::cors::AllowOrigin>,
) -> Router {
    let health_pool = pool.clone();
    let category_repository = std::sync::Arc::new(
        crate::v1::categories::sqlite_repository::SqliteCategoryRepository::new(
            pool.clone(),
        ),
    );
    let routes = Router::<AppState>::new()
        .merge(system_routes())
        .route(
            "/api/v1/lookups/{resource}",
            get(crate::v1::read_models::lookup),
        )
        .route(
            "/api/v1/dashboard/summary",
            get(crate::v1::read_models::dashboard),
        )
        .merge(learning_routes())
        .merge(category_routes())
        .merge(product_routes())
        .merge(brand_and_tag_routes())
        .merge(customer_routes())
        .merge(warehouse_and_inventory_routes())
        .merge(order_routes())
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(AppState { pool, category_repository });

    let cors = CorsLayer::new()
        .allow_origin(allowed_origin)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ])
        .allow_headers([header::CONTENT_TYPE]);
    let request_tracing = TraceLayer::new_for_http()
        .make_span_with(|request: &axum::http::Request<_>| {
            let route = request
                .extensions()
                .get::<MatchedPath>()
                .map(MatchedPath::as_str)
                .unwrap_or("unmatched");
            info_span!(
                "http.request",
                method = %request.method(),
                route,
            )
        })
        .on_response(
            |response: &axum::response::Response,
             latency: std::time::Duration,
             span: &tracing::Span| {
                let status = response.status();
                let latency_ms = latency.as_millis();
                if status.is_server_error() {
                    tracing::event!(
                        parent: span,
                        Level::ERROR,
                        status = %status,
                        latency_ms,
                        "HTTP request completed"
                    );
                } else if status.is_client_error() {
                    tracing::event!(
                        parent: span,
                        Level::WARN,
                        status = %status,
                        latency_ms,
                        "HTTP request completed"
                    );
                } else {
                    tracing::event!(
                        parent: span,
                        Level::INFO,
                        status = %status,
                        latency_ms,
                        "HTTP request completed"
                    );
                }
            },
        )
        .on_failure(DefaultOnFailure::new().level(Level::ERROR));

    let routes = routes.route(
        "/api/v1/health",
        get(move || async move {
            match sqlx::query("SELECT 1").execute(&health_pool).await {
                Ok(_) => axum::http::StatusCode::OK,
                Err(_) => axum::http::StatusCode::SERVICE_UNAVAILABLE,
            }
        }),
    );
    apply_body_limit(routes.layer(cors).layer(request_tracing))
}

#[cfg(not(feature = "lab"))]
fn learning_routes() -> Router<AppState> {
    Router::new()
}

#[cfg(feature = "lab")]
fn learning_routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/learning/chapters", get(learning::list_chapters))
        .route(
            "/api/v1/learning/chapters/run-all",
            post(learning::run_all_chapters),
        )
        .route(
            "/api/v1/learning/chapters/{number}/run",
            post(learning::run_one_chapter),
        )
        .route(
            "/api/v1/learning/chapters/{number}/run-edited",
            post(learning::run_edited_chapter_endpoint),
        )
        .route(
            "/api/v1/learning/chapters/{number}/source",
            get(learning::get_chapter_source),
        )
}

fn system_routes() -> Router<AppState> {
    Router::new().merge(
        SwaggerUi::new("/docs/v1")
            .url("/api-docs/v1/openapi.json", api_docs::openapi()),
    )
}

fn category_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/categories",
            post(categories::handlers::create).get(categories::handlers::list),
        )
        .route(
            "/api/v1/categories/{id}",
            get(categories::handlers::detail)
                .put(categories::handlers::update)
                .delete(categories::handlers::delete),
        )
}

fn product_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/products",
            post(products::handlers::create).get(products::handlers::list),
        )
        .route(
            "/api/v1/products/{id}",
            get(products::handlers::detail)
                .put(products::handlers::update)
                .delete(products::handlers::delete),
        )
}

fn brand_and_tag_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/brands",
            post(named_entities::brands::create)
                .get(named_entities::brands::list),
        )
        .route(
            "/api/v1/brands/{id}",
            get(named_entities::brands::detail)
                .put(named_entities::brands::update)
                .delete(named_entities::brands::delete),
        )
        .route(
            "/api/v1/tags",
            post(named_entities::tags::create).get(named_entities::tags::list),
        )
        .route(
            "/api/v1/tags/{id}",
            get(named_entities::tags::detail)
                .put(named_entities::tags::update)
                .delete(named_entities::tags::delete),
        )
        .route(
            "/api/v1/products/{id}/tags",
            get(named_entities::product_tags::list)
                .put(named_entities::product_tags::replace),
        )
}

fn customer_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/customers",
            post(customers::handlers::create).get(customers::handlers::list),
        )
        .route(
            "/api/v1/customers/{id}",
            get(customers::handlers::detail)
                .put(customers::handlers::update)
                .delete(customers::handlers::delete),
        )
        .route(
            "/api/v1/customers/{id}/addresses",
            post(customers::handlers::address_create)
                .get(customers::handlers::address_list),
        )
        .route(
            "/api/v1/customers/{customer_id}/addresses/{id}",
            get(customers::handlers::address_detail)
                .put(customers::handlers::address_update)
                .delete(customers::handlers::address_delete),
        )
}

fn warehouse_and_inventory_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/warehouses",
            post(warehouses::handlers::create).get(warehouses::handlers::list),
        )
        .route(
            "/api/v1/warehouses/{id}",
            get(warehouses::handlers::detail)
                .put(warehouses::handlers::update)
                .delete(warehouses::handlers::delete),
        )
        .route(
            "/api/v1/warehouses/{id}/inventory",
            get(inventory::handlers::balances),
        )
        .route(
            "/api/v1/warehouses/{id}/inventory-adjustments",
            post(inventory::handlers::adjust),
        )
        .route(
            "/api/v1/warehouses/{id}/movements",
            get(inventory::handlers::movements),
        )
}

fn order_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/orders",
            post(orders::handlers::create).get(orders::handlers::list),
        )
        .route(
            "/api/v1/orders/{id}/items/{product_id}",
            axum::routing::patch(crate::v1::order_edit::update_quantity),
        )
        .route(
            "/api/v1/orders/{id}/items",
            axum::routing::put(crate::v1::order_edit::replace_items),
        )
        .route(
            "/api/v1/orders/{id}",
            get(orders::handlers::get).put(crate::v1::order_edit::update_order),
        )
        .route(
            "/api/v1/orders/{id}/confirm",
            post(orders::handlers::confirm),
        )
        .route("/api/v1/orders/{id}/cancel", post(orders::handlers::cancel))
}

async fn method_not_allowed() -> AppError {
    AppError::MethodNotAllowed
}
