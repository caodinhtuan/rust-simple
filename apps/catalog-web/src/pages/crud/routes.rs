//! CRUD URL construction, navigation matching, and list query state.

use crate::forms::{EntityConfig, encode_query_value};

pub(crate) const PAGE_SIZE: u32 = 10;

pub(crate) fn is_navigation_active(target: &str, current_path: &str) -> bool {
    current_path == target || current_path.starts_with(&format!("{target}/"))
}

pub(crate) fn customer_addresses_route(customer_id: &str) -> String {
    format!("/customers/{customer_id}/addresses")
}

pub(crate) fn collection_route(
    config: &EntityConfig,
    parent_id: &str,
) -> String {
    if config.parented {
        format!("/customers/{parent_id}/addresses")
    } else {
        format!("/{}", config.path.rsplit('/').next().unwrap_or_default())
    }
}

pub(crate) fn detail_route(
    config: &EntityConfig,
    parent_id: &str,
    record_id: &str,
) -> String {
    format!("{}/{}", collection_route(config, parent_id), record_id)
}

pub(crate) fn create_route(config: &EntityConfig, parent_id: &str) -> String {
    format!("{}/new", collection_route(config, parent_id))
}

pub(crate) fn edit_route(
    config: &EntityConfig,
    parent_id: &str,
    record_id: &str,
) -> String {
    format!("{}/{}/edit", collection_route(config, parent_id), record_id)
}

pub(crate) fn list_query(
    page: u32,
    page_size: u32,
    search: &str,
    category_id: &str,
    status: &str,
) -> String {
    let mut query =
        vec![format!("page={page}"), format!("per_page={page_size}")];
    for (key, value) in
        [("q", search), ("category_id", category_id), ("status", status)]
    {
        if !value.trim().is_empty() {
            query.push(format!("{key}={}", encode_query_value(value.trim())));
        }
    }
    query.join("&")
}

#[cfg(test)]
mod tests {
    use super::{
        PAGE_SIZE, collection_route, create_route, customer_addresses_route,
        detail_route, edit_route, is_navigation_active, list_query,
    };
    use crate::forms::config;

    #[test]
    fn each_standard_object_keeps_separate_crud_routes() {
        for resource in [
            "categories",
            "products",
            "brands",
            "tags",
            "customers",
            "warehouses",
        ] {
            let config = config(resource);
            let collection = format!("/{resource}");
            assert_eq!(collection_route(&config, ""), collection);
            assert_eq!(create_route(&config, ""), format!("{collection}/new"));
            assert_eq!(
                detail_route(&config, "", "42"),
                format!("{collection}/42")
            );
            assert_eq!(
                edit_route(&config, "", "42"),
                format!("{collection}/42/edit")
            );
        }
    }

    #[test]
    fn address_routes_keep_customer_owner_in_every_operation() {
        let addresses = config("addresses");
        assert_eq!(collection_route(&addresses, "7"), "/customers/7/addresses");
        assert_eq!(create_route(&addresses, "7"), "/customers/7/addresses/new");
        assert_eq!(
            detail_route(&addresses, "7", "12"),
            "/customers/7/addresses/12"
        );
        assert_eq!(
            edit_route(&addresses, "7", "12"),
            "/customers/7/addresses/12/edit"
        );
    }

    #[test]
    fn list_query_keeps_server_filters_encoded_and_pageable() {
        assert_eq!(
            list_query(3, PAGE_SIZE, "blue book", "5", "active"),
            "page=3&per_page=10&q=blue%20book&category_id=5&status=active"
        );
        assert_eq!(list_query(1, PAGE_SIZE, "", "", ""), "page=1&per_page=10");
    }

    #[test]
    fn nested_address_pages_belong_to_customer_navigation() {
        let path = "/customers/1/addresses/1";
        assert!(is_navigation_active("/customers", path));
    }

    #[test]
    fn customer_address_route_keeps_its_owner_context() {
        assert_eq!(customer_addresses_route("27"), "/customers/27/addresses");
    }

    #[test]
    fn customer_detail_does_not_activate_address_navigation() {
        let path = "/customers/27/edit";
        assert!(is_navigation_active("/customers", path));
    }
}
