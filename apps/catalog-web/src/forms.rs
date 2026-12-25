//! Form metadata and pure transformations shared by standard CRUD pages.
//!
//! This module does not render HTML or make network requests. It defines each
//! entity's fields and converts browser strings into the JSON shape expected
//! by the corresponding API endpoint.

use serde_json::{Map, Number, Value};
use std::collections::HashMap;

/// Describes how a field is edited and serialized for an API request.
#[derive(Clone, Copy)]
pub(crate) enum FieldKind {
    /// A required string value.
    Text,
    /// A string where blank input is represented as JSON `null`.
    OptionalText,
    /// A whole-number value parsed from the browser's string input.
    Integer,
    /// A choice from a fixed, known set of string values.
    Select(&'static [&'static str]),
    /// A foreign-key selector; the bool indicates whether no selection is allowed.
    ReferenceSelect(&'static str, bool),
}

/// One field in an entity form, connecting its API key to its input type.
#[derive(Clone)]
pub(crate) struct FieldSpec {
    pub name: &'static str,
    pub kind: FieldKind,
}

/// API endpoint and ordered business fields shared by form and detail pages.
#[derive(Clone)]
pub(crate) struct EntityConfig {
    pub title: &'static str,
    pub path: &'static str,
    pub parented: bool,
    pub fields: Vec<FieldSpec>,
}

/// Construct field metadata; visible labels come from locale message IDs.
fn field(name: &'static str, kind: FieldKind) -> FieldSpec {
    FieldSpec { name, kind }
}

/// Return the endpoint and form fields for a sidebar resource key.
///
/// The returned configuration drives both form rendering and request payload
/// creation. Addresses are nested under a customer, so `parented` changes their
/// collection/detail URL shape.
pub(crate) fn config(key: &str) -> EntityConfig {
    let text = FieldKind::Text;
    let integer = FieldKind::Integer;
    let status = FieldKind::Select(&["active", "inactive"]);
    match key {
        "categories" => EntityConfig {
            title: "Categories",
            path: "/categories",
            parented: false,
            fields: vec![
                field("name", text),
                field("description", FieldKind::OptionalText),
            ],
        },
        "products" => EntityConfig {
            title: "Products",
            path: "/products",
            parented: false,
            fields: vec![
                field("name", text),
                field("sku", text),
                field("status", status),
                field("price_vnd", integer),
                field(
                    "category_id",
                    FieldKind::ReferenceSelect("/categories", false),
                ),
                field("brand_id", FieldKind::ReferenceSelect("/brands", true)),
            ],
        },
        "brands" | "tags" => EntityConfig {
            title: if key == "brands" { "Brands" } else { "Tags" },
            path: if key == "brands" { "/brands" } else { "/tags" },
            parented: false,
            fields: vec![field("name", text)],
        },
        "customers" => EntityConfig {
            title: "Customers",
            path: "/customers",
            parented: false,
            fields: vec![
                field("full_name", text),
                field("email", text),
                field("status", status),
            ],
        },
        "addresses" => EntityConfig {
            title: "Customer addresses",
            path: "/customers",
            parented: true,
            fields: vec![
                field("recipient_name", text),
                field("phone", text),
                field("address_line", text),
                field("city", text),
            ],
        },
        "warehouses" => EntityConfig {
            title: "Warehouses",
            path: "/warehouses",
            parented: false,
            fields: vec![
                field("name", text),
                field("code", text),
                field("status", status),
            ],
        },
        _ => EntityConfig {
            title: "Categories",
            path: "/categories",
            parented: false,
            fields: vec![field("name", text)],
        },
    }
}

/// Convert browser string values into a JSON object suitable for create/update.
///
/// Text inputs arrive from HTML as strings; this function performs the type
/// conversions once, before any network request is sent. Invalid integers or
/// missing required references return an error instead of malformed JSON.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct BodyError {
    pub field: &'static str,
    pub message_id: &'static str,
}

pub(crate) fn make_body(
    fields: &[FieldSpec],
    values: &HashMap<String, String>,
) -> Result<Value, BodyError> {
    let mut body = Map::new();
    for field in fields {
        let raw = values
            .get(field.name)
            .map(String::as_str)
            .unwrap_or_default();
        let value = match field.kind {
            FieldKind::Text | FieldKind::Select(_) => {
                Value::String(raw.to_owned())
            }
            FieldKind::OptionalText => {
                if raw.trim().is_empty() {
                    Value::Null
                } else {
                    Value::String(raw.to_owned())
                }
            }
            FieldKind::Integer => Value::Number(Number::from(
                parse_integer(raw).map_err(|_| BodyError {
                    field: field.name,
                    message_id: "ui-field-invalid-integer",
                })?,
            )),
            FieldKind::ReferenceSelect(_, optional) => {
                if optional && raw.trim().is_empty() {
                    Value::Null
                } else {
                    Value::Number(Number::from(raw.parse::<i64>().map_err(
                        |_| BodyError {
                            field: field.name,
                            message_id: "ui-field-invalid-selection",
                        },
                    )?))
                }
            }
        };
        body.insert(field.name.to_owned(), value);
    }
    Ok(Value::Object(body))
}

/// Parse an integer entered with or without visual thousands separators.
pub(crate) fn parse_integer(
    value: &str,
) -> Result<i64, std::num::ParseIntError> {
    value.replace(',', "").trim().parse::<i64>()
}

/// Keep only an optional leading minus sign and decimal digits while typing.
pub(crate) fn normalize_integer_input(value: &str) -> String {
    let negative = value.trim_start().starts_with('-');
    let digits = value
        .chars()
        .filter(char::is_ascii_digit)
        .collect::<String>();
    if negative { format!("-{digits}") } else { digits }
}

/// Group an integer's digits by thousands for display without changing its value.
pub(crate) fn format_integer(value: &str) -> String {
    let normalized = normalize_integer_input(value);
    let (sign, digits) = normalized
        .strip_prefix('-')
        .map_or(("", normalized.as_str()), |digits| ("-", digits));
    let first_group_len = digits.len() % 3;
    let mut formatted = String::with_capacity(digits.len() + digits.len() / 3);
    formatted.push_str(sign);
    if first_group_len > 0 {
        formatted.push_str(&digits[..first_group_len]);
    }
    for (index, group) in
        digits.as_bytes()[first_group_len..].chunks(3).enumerate()
    {
        if first_group_len > 0 || index > 0 {
            formatted.push(',');
        }
        formatted.push_str(std::str::from_utf8(group).unwrap_or_default());
    }
    formatted
}

/// Create initial values for select fields and optional reference fields.
///
/// Other inputs naturally start blank, so they do not need entries in the map.
pub(crate) fn default_values(fields: &[FieldSpec]) -> HashMap<String, String> {
    fields
        .iter()
        .filter_map(|field| match field.kind {
            FieldKind::Select(options) => options
                .first()
                .map(|option| (field.name.to_owned(), (*option).to_owned())),
            FieldKind::ReferenceSelect(path, optional)
                if optional && !path.is_empty() =>
            {
                Some((field.name.to_owned(), String::new()))
            }
            _ => None,
        })
        .collect()
}

/// Build the products collection URL with pagination and optional filters.
pub(crate) fn product_list_path(
    page: u32,
    per_page: u32,
    search: &str,
    category_id: &str,
    status: &str,
) -> String {
    let mut query =
        vec![format!("page={page}"), format!("per_page={per_page}")];
    if !search.trim().is_empty() {
        query.push(format!("q={}", encode_query_value(search.trim())));
    }
    if !category_id.trim().is_empty() {
        query.push(format!(
            "category_id={}",
            encode_query_value(category_id.trim())
        ));
    }
    if !status.trim().is_empty() {
        query.push(format!("status={}", encode_query_value(status.trim())));
    }
    format!("/products?{}", query.join("&"))
}

/// Percent-encode query values so spaces and reserved characters stay in one value.
pub(crate) fn encode_query_value(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Build a detail URL, accounting for customer-owned nested addresses.
pub(crate) fn entity_path(
    config: &EntityConfig,
    parent_id: &str,
    record_id: &str,
) -> String {
    if config.parented {
        format!("{}/{}/addresses/{}", config.path, parent_id, record_id)
    } else {
        format!("{}/{}", config.path, record_id)
    }
}

/// Check that a browser-provided ID is a positive integer.
pub(crate) fn positive_id(value: &str) -> bool {
    value.parse::<i64>().is_ok_and(|id| id > 0)
}

#[cfg(test)]
mod tests {
    use super::{
        FieldKind, config, default_values, entity_path, format_integer,
        make_body, normalize_integer_input, parse_integer, positive_id,
        product_list_path,
    };
    use serde_json::{Value, json};
    use std::collections::HashMap;

    #[test]
    fn category_form_sends_optional_description_as_null() {
        let category = config("categories");
        let body = make_body(
            &category.fields,
            &HashMap::from([("name".to_owned(), "Rust books".to_owned())]),
        )
        .expect("valid form body");
        assert_eq!(body, json!({"name": "Rust books", "description": null}));
    }

    #[test]
    fn product_form_preserves_integer_fields_and_optional_brand() {
        let product = config("products");
        let values = HashMap::from([
            ("category_id".to_owned(), "3".to_owned()),
            ("sku".to_owned(), "RUST-01".to_owned()),
            ("name".to_owned(), "Rust Book".to_owned()),
            ("price_vnd".to_owned(), "120000".to_owned()),
            ("status".to_owned(), "active".to_owned()),
        ]);
        let body =
            make_body(&product.fields, &values).expect("valid product body");
        assert_eq!(body["category_id"], 3);
        assert_eq!(body["price_vnd"], 120000);
        assert_eq!(body["brand_id"], Value::Null);
    }

    #[test]
    fn integer_display_uses_thousands_separators_without_changing_value() {
        assert_eq!(normalize_integer_input("-"), "-");
        assert_eq!(normalize_integer_input("-11"), "-11");
        assert_eq!(format_integer("1234567"), "1,234,567");
        assert_eq!(format_integer("-1234567"), "-1,234,567");
        assert_eq!(parse_integer("1,234,567").unwrap(), 1_234_567);
    }

    #[test]
    fn invalid_integer_form_value_is_rejected_before_request() {
        let error = make_body(
            &config("products").fields,
            &HashMap::from([
                ("category_id".to_owned(), "abc".to_owned()),
                ("price_vnd".to_owned(), "120000".to_owned()),
            ]),
        )
        .expect_err("invalid integer should fail");
        assert_eq!(error.field, "category_id");
        assert_eq!(error.message_id, "ui-field-invalid-selection");
    }

    #[test]
    fn nested_address_path_contains_owner_and_record_ids() {
        assert_eq!(
            entity_path(&config("addresses"), "7", "12"),
            "/customers/7/addresses/12"
        );
    }

    #[test]
    fn only_positive_integer_ids_are_valid() {
        assert!(positive_id("9"));
        assert!(!positive_id("0"));
        assert!(!positive_id("abc"));
    }

    #[test]
    fn new_forms_start_with_the_first_allowed_status() {
        let product = config("products");
        let values = default_values(&product.fields);
        assert_eq!(product.title, "Products");
        assert_eq!(values.get("status").map(String::as_str), Some("active"));
        assert!(product.fields.iter().any(|field| matches!(
            field.kind,
            FieldKind::Select(options) if options == ["active", "inactive"]
        )));
    }

    #[test]
    fn product_list_path_encodes_search_and_includes_active_filters() {
        assert_eq!(
            product_list_path(2, 20, "rust book", "4", "active"),
            "/products?page=2&per_page=20&q=rust%20book&category_id=4&status=active"
        );
    }
}
