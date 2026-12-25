//! PostgreSQL v2 router composition.

use crate::apply_body_limit;
use axum::{
    Router,
    http::{Method, StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use sqlx::PgPool;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use utoipa_swagger_ui::SwaggerUi;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
}

pub fn build(
    pool: PgPool,
    allowed_origin: impl Into<tower_http::cors::AllowOrigin>,
) -> Router {
    let allowed_origin = allowed_origin.into();
    version_router(pool, allowed_origin.clone())
        .route("/health", get(crate::health))
        .route("/ping", get(crate::ping))
        .merge(
            SwaggerUi::new("/docs")
                .url("/api-docs/openapi.json", super::api_docs::openapi()),
        )
        .fallback(|| async { crate::AppError::RouteNotFound })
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
    pool: PgPool,
    allowed_origin: impl Into<tower_http::cors::AllowOrigin>,
) -> Router {
    let health_pool = pool.clone();
    let routes = Router::new()
        .route(
            "/api/v2/lookups/{resource}",
            get(crate::v2::read_models::lookup),
        )
        .route(
            "/api/v2/dashboard/summary",
            get(crate::v2::read_models::dashboard),
        )
        .merge(learning_routes())
        .route(
            "/api/v2/categories",
            get(super::categories::handlers::list)
                .post(super::categories::handlers::create),
        )
        .route(
            "/api/v2/categories/{id}",
            get(super::categories::handlers::detail)
                .put(super::categories::handlers::update)
                .delete(super::categories::handlers::delete),
        )
        .route(
            "/api/v2/products",
            get(super::products::handlers::list)
                .post(super::products::handlers::create),
        )
        .route(
            "/api/v2/products/{id}",
            get(super::products::handlers::detail)
                .put(super::products::handlers::update)
                .delete(super::products::handlers::delete),
        )
        .route(
            "/api/v2/products/{id}/tags",
            get(super::named_entities::product_tags::list)
                .put(super::named_entities::product_tags::replace),
        )
        .route(
            "/api/v2/brands",
            get(super::named_entities::brands::list)
                .post(super::named_entities::brands::create),
        )
        .route(
            "/api/v2/brands/{id}",
            get(super::named_entities::brands::detail)
                .put(super::named_entities::brands::update)
                .delete(super::named_entities::brands::delete),
        )
        .route(
            "/api/v2/tags",
            get(super::named_entities::tags::list)
                .post(super::named_entities::tags::create),
        )
        .route(
            "/api/v2/tags/{id}",
            get(super::named_entities::tags::detail)
                .put(super::named_entities::tags::update)
                .delete(super::named_entities::tags::delete),
        )
        .route(
            "/api/v2/warehouses",
            get(super::warehouses::handlers::list)
                .post(super::warehouses::handlers::create),
        )
        .route(
            "/api/v2/warehouses/{id}",
            get(super::warehouses::handlers::detail)
                .put(super::warehouses::handlers::update)
                .delete(super::warehouses::handlers::delete),
        )
        .route(
            "/api/v2/customers",
            get(super::customers::handlers::list)
                .post(super::customers::handlers::create),
        )
        .route(
            "/api/v2/customers/{customer_id}",
            get(super::customers::handlers::detail)
                .put(super::customers::handlers::update)
                .delete(super::customers::handlers::delete),
        )
        .route(
            "/api/v2/customers/{customer_id}/addresses",
            get(super::customers::handlers::address_list)
                .post(super::customers::handlers::address_create),
        )
        .route(
            "/api/v2/customers/{customer_id}/addresses/{address_id}",
            get(super::customers::handlers::address_detail)
                .put(super::customers::handlers::address_update)
                .delete(super::customers::handlers::address_delete),
        )
        .route(
            "/api/v2/warehouses/{warehouse_id}/inventory-adjustments",
            axum::routing::post(super::inventory::handlers::adjust),
        )
        .route(
            "/api/v2/warehouses/{warehouse_id}/inventory",
            get(super::inventory::handlers::balances),
        )
        .route(
            "/api/v2/warehouses/{warehouse_id}/movements",
            get(super::inventory::handlers::movements),
        )
        .route(
            "/api/v2/orders",
            get(super::orders::handlers::list)
                .post(super::orders::handlers::create),
        )
        .route(
            "/api/v2/orders/{id}/items/{product_id}",
            axum::routing::patch(crate::v2::order_edit::update_quantity),
        )
        .route(
            "/api/v2/orders/{id}/items",
            axum::routing::put(crate::v2::order_edit::replace_items),
        )
        .route(
            "/api/v2/orders/{id}",
            get(super::orders::handlers::get)
                .put(crate::v2::order_edit::update_order),
        )
        .route(
            "/api/v2/orders/{id}/confirm",
            axum::routing::post(super::orders::handlers::confirm),
        )
        .route(
            "/api/v2/orders/{id}/cancel",
            axum::routing::post(super::orders::handlers::cancel),
        )
        //.route("/api-docs/openapi.json", get(openapi_json))
        .merge(
            SwaggerUi::new("/docs/v2")
                .url("/api-docs/v2/openapi.json", super::api_docs::openapi()),
        )
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(AppState { pool });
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
    let routes = routes.route(
        "/api/v2/health",
        get(move || async move {
            match sqlx::query("SELECT 1").execute(&health_pool).await {
                Ok(_) => StatusCode::OK,
                Err(_) => StatusCode::SERVICE_UNAVAILABLE,
            }
        }),
    );
    apply_body_limit(routes.layer(cors).layer(TraceLayer::new_for_http()))
}

async fn method_not_allowed() -> impl IntoResponse {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        axum::Json(serde_json::json!({
            "error": { "code": "method_not_allowed", "message": "Method not allowed" }
        })),
    )
}

#[cfg(not(feature = "lab"))]
fn learning_routes() -> Router<AppState> {
    Router::new()
}

#[cfg(feature = "lab")]
fn learning_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v2/learning/chapters",
            get(crate::learning::list_chapters),
        )
        .route(
            "/api/v2/learning/chapters/run-all",
            axum::routing::post(crate::learning::run_all_chapters),
        )
        .route(
            "/api/v2/learning/chapters/{number}/run",
            axum::routing::post(crate::learning::run_one_chapter),
        )
        .route(
            "/api/v2/learning/chapters/{number}/run-edited",
            axum::routing::post(crate::learning::run_edited_chapter_endpoint),
        )
        .route(
            "/api/v2/learning/chapters/{number}/source",
            get(crate::learning::get_chapter_source),
        )
}
