use catalog_api::products::model::{ProductInput, ProductStatus};

fn input(sku: &str) -> ProductInput {
    ProductInput {
        category_id: 1,
        brand_id: None,
        sku: sku.to_owned(),
        name: "Keyboard".to_owned(),
        price_vnd: 100_000,
        status: ProductStatus::Active,
    }
}

#[test]
fn blank_sku_is_rejected() {
    assert!(input("   ").validate().is_err());
}

#[test]
fn valid_product_normalizes_sku_and_name() {
    let product = ProductInput {
        category_id: 9,
        brand_id: None,
        sku: "  rust-001 ".into(),
        name: "  Bàn phím 日本語  ".into(),
        price_vnd: 0,
        status: ProductStatus::Active,
    }
    .validate()
    .expect("valid input");
    assert_eq!(product.category_id, 9);
    assert_eq!(product.sku, "RUST-001");
    assert_eq!(product.name, "Bàn phím 日本語");
    assert_eq!(product.price_vnd, 0);
    assert_eq!(product.status, ProductStatus::Active);
}

#[test]
fn product_sku_accepts_boundaries_and_rejects_invalid_characters() {
    let max_length_sku = "A".repeat(32);
    for sku in ["ABC", max_length_sku.as_str()] {
        assert!(input(sku).validate().is_ok(), "{sku}");
    }
    let too_long_sku = "A".repeat(33);
    for sku in ["", " AB ", "AA_1", "A B C", "ééé", too_long_sku.as_str()] {
        assert!(input(sku).validate().is_err(), "{sku}");
    }
}

#[test]
fn product_name_counts_unicode_characters_and_checks_bounds() {
    let mut product = input("ABC");
    product.name = "界".repeat(200);
    assert!(product.validate().is_ok());
    let mut product = input("ABC");
    product.name = "界".repeat(201);
    assert!(product.validate().is_err());
    let mut product = input("ABC");
    product.name = " \t ".into();
    assert!(product.validate().is_err());
}

#[test]
fn category_id_and_price_must_be_non_negative_with_positive_category() {
    for category_id in [0, -1] {
        let mut product = input("ABC");
        product.category_id = category_id;
        assert!(product.validate().is_err());
    }
    let mut product = input("ABC");
    product.price_vnd = -1;
    assert!(product.validate().is_err());
}

#[test]
fn status_json_is_a_closed_lowercase_enum() {
    let active: ProductStatus = serde_json::from_str("\"active\"").unwrap();
    let inactive: ProductStatus = serde_json::from_str("\"inactive\"").unwrap();
    assert_eq!(active, ProductStatus::Active);
    assert_eq!(inactive, ProductStatus::Inactive);
    assert!(serde_json::from_str::<ProductStatus>("\"Active\"").is_err());
    assert!(serde_json::from_str::<ProductStatus>("\"archived\"").is_err());
}

#[test]
fn product_input_rejects_unknown_fields_and_fractional_price() {
    let unknown_field = serde_json::json!({
        "category_id": 1,
        "sku": "ABC",
        "name": "Keyboard",
        "price_vnd": 100,
        "status": "active",
        "unexpected": true
    });
    assert!(serde_json::from_value::<ProductInput>(unknown_field).is_err());

    let fractional_price = serde_json::json!({
        "category_id": 1,
        "sku": "ABC",
        "name": "Keyboard",
        "price_vnd": 100.5,
        "status": "active"
    });
    assert!(serde_json::from_value::<ProductInput>(fractional_price).is_err());
}
