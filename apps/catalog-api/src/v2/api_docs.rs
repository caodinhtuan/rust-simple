//! OpenAPI contract for the PostgreSQL-backed API build.

use crate::{
    HealthResponse,
    error::{ApiErrorDetail, ApiErrorResponse},
    learning,
    v2::{
        categories::handlers as categories,
        customers::handlers as customers,
        inventory::handlers as inventory,
        named_entities::{self, product_tags},
        orders::handlers as orders,
        products::handlers as products,
        warehouses::handlers as warehouses,
    },
};
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Rust Commerce Catalog API",
        version = "2.0.0",
        description = "PostgreSQL-backed implementation of the catalog HTTP contract."
    ),
    paths(
        crate::health,
        crate::v2::order_edit::replace_items,
        crate::v2::order_edit::update_order,
        crate::v2::order_edit::update_quantity,
        crate::v2::read_models::lookup,
        crate::v2::read_models::dashboard,
        categories::create,
        categories::list,
        categories::detail,
        categories::update,
        categories::delete,
        products::create,
        products::list,
        products::detail,
        products::update,
        products::delete,
        named_entities::brands::create,
        named_entities::brands::list,
        named_entities::brands::detail,
        named_entities::brands::update,
        named_entities::brands::delete,
        named_entities::tags::create,
        named_entities::tags::list,
        named_entities::tags::detail,
        named_entities::tags::update,
        named_entities::tags::delete,
        product_tags::list,
        product_tags::replace,
        customers::create,
        customers::list,
        customers::detail,
        customers::update,
        customers::delete,
        customers::address_create,
        customers::address_list,
        customers::address_detail,
        customers::address_update,
        customers::address_delete,
        warehouses::create,
        warehouses::list,
        warehouses::detail,
        warehouses::update,
        warehouses::delete,
        inventory::adjust,
        inventory::balances,
        inventory::movements,
        orders::create,
        orders::get,
        orders::list,
        orders::confirm,
        orders::cancel,
        learning::list_chapters,
        learning::get_chapter_source,
        learning::run_one_chapter,
        learning::run_edited_chapter_endpoint,
        learning::run_all_chapters
    ),
    components(schemas(HealthResponse, ApiErrorResponse, ApiErrorDetail)),
    tags(
        (name = "categories", description = "Product category CRUD"),
        (name = "products", description = "Product CRUD and catalog details"),
        (name = "named-entities", description = "Brand and tag CRUD"),
        (name = "product-tags", description = "Product-to-tag assignments"),
        (name = "customers", description = "Customer CRUD"),
        (name = "addresses", description = "Customer-owned address CRUD"),
        (name = "warehouses", description = "Warehouse CRUD"),
        (name = "inventory", description = "Stock balance and movement ledger"),
        (name = "orders", description = "Draft, confirmation, and cancellation"),
        (name = "rust-learning", description = "Runnable Rust Book examples")
    )
)]
pub struct ApiDoc;

pub fn openapi() -> utoipa::openapi::OpenApi {
    let mut doc = ApiDoc::openapi();
    doc.paths.paths = doc
        .paths
        .paths
        .into_iter()
        .map(|(path, item)| (path.replacen("/api/v1/", "/api/v2/", 1), item))
        .collect();
    crate::shared::openapi::assign_operation_ids(&mut doc);
    if !cfg!(feature = "lab") {
        doc.paths
            .paths
            .retain(|path, _| !path.starts_with("/api/v2/learning/"));
    }
    doc
}

#[cfg(test)]
mod tests {
    use super::openapi;

    #[test]
    fn list_filters_are_optional_query_parameters() {
        let document = serde_json::to_value(openapi()).unwrap();
        for (path, item) in document["paths"].as_object().unwrap() {
            if let Some(parameters) = item["get"]["parameters"].as_array() {
                for parameter in parameters {
                    let name = parameter["name"].as_str().unwrap();
                    if path.contains(&format!("{{{name}}}")) {
                        assert_eq!(parameter["in"], "path", "{path}: {name}");
                    } else {
                        assert_eq!(parameter["in"], "query", "{path}: {name}");
                        assert_eq!(
                            parameter["required"], false,
                            "{path}: {name}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn documents_the_v2_http_contract_routes() {
        let document = serde_json::to_value(openapi())
            .expect("serialize v2 OpenAPI document");
        for path in [
            "/health",
            "/api/v2/categories",
            "/api/v2/products/{id}/tags",
            "/api/v2/customers/{customer_id}/addresses/{address_id}",
            "/api/v2/warehouses/{warehouse_id}/inventory-adjustments",
            "/api/v2/orders/{id}/confirm",
            "/api/v2/learning/chapters/{number}/source",
        ] {
            if path.contains("/learning/") && !cfg!(feature = "lab") {
                continue;
            }
            assert!(
                document["paths"][path].is_object(),
                "missing OpenAPI path {path}"
            );
        }
        assert_eq!(document["info"]["version"], "2.0.0");
    }
}
