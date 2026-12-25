//! Pure field, label, and display conversion helpers for shared CRUD pages.

use crate::formatting::DisplayFormat;
use crate::forms::FieldSpec;
use serde_json::Value;

use std::collections::HashMap;

/// Turn an API detail object into browser string values for editor controls.
/// JSON nulls become blank inputs; numbers become decimal text.
pub(crate) fn form_values_from_record(
    fields: &[FieldSpec],
    record: &Value,
) -> HashMap<String, String> {
    fields
        .iter()
        .map(|field| {
            let value = &record[field.name];
            let value = if value.is_null() {
                String::new()
            } else {
                value
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| value.to_string())
            };
            (field.name.to_owned(), value)
        })
        .collect()
}

/// Choose visible table columns from the first row, hiding verbose timestamps.
pub(crate) fn table_columns(rows: &[Value]) -> Vec<String> {
    let Some(object) = rows.first().and_then(Value::as_object) else {
        return Vec::new();
    };
    let preferred = [
        "id",
        "name",
        "sku",
        "email",
        "full_name",
        "tags",
        "status",
        "price_vnd",
        "category_id",
        "brand_id",
        "code",
        "city",
        "recipient_name",
        "description",
    ];
    let mut columns = preferred
        .iter()
        .filter(|column| object.contains_key(**column))
        .take(6)
        .map(|column| (*column).to_owned())
        .collect::<Vec<_>>();
    for column in object.keys() {
        if columns.len() == 6 {
            break;
        }
        if !columns.contains(column) {
            columns.push(column.clone());
        }
    }
    columns
}

pub(crate) fn column_label_key(column: &str) -> &'static str {
    match column {
        "id" => "ui-column-id",
        "sku" => "ui-column-sku",
        "price_vnd" => "ui-column-price",
        "category_id" => "ui-column-category",
        "brand_id" => "ui-column-brand",
        "customer_id" => "ui-customer",
        "warehouse_id" => "ui-warehouses",
        "product_id" => "ui-products",
        "address_id" => "ui-delivery-address",
        "tags" => "ui-column-tags",
        "name" => "ui-column-name",
        "email" => "ui-column-email",
        "full_name" => "ui-column-full-name",
        "status" => "ui-column-status",
        "category" => "ui-column-category",
        "brand" => "ui-column-brand",
        "code" => "ui-column-code",
        "city" => "ui-column-city",
        "recipient_name" => "ui-column-recipient",
        "phone" => "field-phone",
        "address_line" => "field-address-line",
        "description" => "ui-column-description",
        "created_at" => "ui-column-created-at",
        "updated_at" => "ui-column-updated-at",
        _ => "ui-column-default",
    }
}

pub(crate) fn field_placeholder_key(field: &str) -> &'static str {
    match field {
        "name" => "ui-placeholder-name",
        "sku" => "ui-placeholder-sku",
        "email" => "ui-placeholder-email",
        "code" => "ui-placeholder-code",
        "price_vnd" => "ui-placeholder-price",
        _ => "",
    }
}

pub(crate) fn field_label_key(field: &str) -> &'static str {
    match field {
        "name" => "field-name",
        "description" => "field-description",
        "category_id" => "field-category-id",
        "brand_id" => "field-brand-id",
        "sku" => "field-sku",
        "price_vnd" => "field-price-vnd",
        "status" => "field-status",
        "email" => "field-email",
        "full_name" => "field-full-name",
        "recipient_name" => "field-recipient-name",
        "phone" => "field-phone",
        "address_line" => "field-address-line",
        "city" => "field-city",
        "code" => "field-code",
        _ => "ui-column-default",
    }
}

pub(crate) fn status_label_key(status: &str) -> &'static str {
    match status {
        "active" => "ui-active",
        "inactive" => "ui-inactive",
        "confirmed" => "ui-confirmed",
        "cancelled" => "ui-cancelled",
        "draft" => "ui-draft",
        _ => "ui-column-default",
    }
}

pub(crate) fn resource_title_key(title: &str) -> &'static str {
    match title {
        "Products" => "ui-products",
        "Categories" => "ui-categories",
        "Brands" => "ui-brands",
        "Tags" => "ui-tags",
        "Customers" => "ui-customers",
        "Customer addresses" => "ui-addresses",
        "Warehouses" => "ui-warehouses",
        _ => "ui-commerce-data",
    }
}

pub(crate) fn create_action_key(title: &str) -> &'static str {
    match title {
        "Products" => "ui-add-product",
        "Categories" => "ui-add-category",
        "Brands" => "ui-add-brand",
        "Tags" => "ui-add-tag",
        "Customers" => "ui-add-customer",
        "Customer addresses" => "ui-add-address",
        "Warehouses" => "ui-add-warehouse",
        _ => "ui-add-record",
    }
}

/// Format API values for display without mutating data sent back to the API.
pub(crate) fn display_cell(
    column: &str,
    value: &Value,
    locale: &str,
) -> String {
    DisplayFormat::new(locale).cell(column, value)
}

pub(crate) fn resource_description(title: &str) -> &'static str {
    match title {
        "Products" => "ui-resource-products-description",
        "Categories" => "ui-resource-categories-description",
        "Brands" => "ui-resource-brands-description",
        "Tags" => "ui-resource-tags-description",
        "Customers" => "ui-resource-customers-description",
        "Customer addresses" => "ui-resource-addresses-description",
        "Warehouses" => "ui-resource-warehouses-description",
        _ => "ui-resource-default-description",
    }
}
