use catalog_api::{AppError, categories::model::CategoryInput};

#[test]
fn rejects_blank_name() {
    let error =
        CategoryInput { name: " \t\n\u{3000} ".to_owned(), description: None }
            .validate()
            .expect_err("blank name must be rejected");

    match error {
        AppError::Validation { fields } => {
            assert_eq!(
                fields.get("name").map(String::as_str),
                Some("must not be blank")
            );
        }
        other => panic!("expected field validation, got {other:?}"),
    }
}

#[test]
fn trims_unicode_whitespace_before_counting_name() {
    let actual = CategoryInput {
        name: format!("\u{2003}\t{}\n\u{3000}", "é".repeat(100)),
        description: None,
    }
    .validate()
    .expect("trimmed boundary is valid");
    assert_eq!(actual.name, "é".repeat(100));
}

#[test]
fn rejects_name_above_one_hundred_characters() {
    let error = CategoryInput { name: "é".repeat(101), description: None }
        .validate()
        .expect_err("overlong name");
    assert!(
        matches!(error, AppError::Validation { fields } if fields.contains_key("name"))
    );
}

#[test]
fn accepts_unicode_name_boundaries() {
    for name in ["ế".to_owned(), "ế".repeat(100)] {
        let actual = CategoryInput { name: name.clone(), description: None }
            .validate()
            .expect("valid Unicode scalar boundary");
        assert_eq!(actual.name, name);
    }
}

#[test]
fn preserves_case_and_internal_spaces() {
    let actual =
        CategoryInput { name: "  Rust  Book  ".to_owned(), description: None }
            .validate()
            .expect("valid name");
    assert_eq!(actual.name, "Rust  Book");
}

#[test]
fn rejects_description_above_one_thousand_characters() {
    let error = CategoryInput {
        name: "Rust".to_owned(),
        description: Some("ế".repeat(1001)),
    }
    .validate()
    .expect_err("overlong description");
    assert!(
        matches!(error, AppError::Validation { fields } if fields.contains_key("description"))
    );
}

#[test]
fn preserves_optional_description_and_unicode_boundary() {
    for description in [
        None,
        Some(String::new()),
        Some("  notes  ".to_owned()),
        Some("ế".repeat(1000)),
    ] {
        let actual = CategoryInput {
            name: "Rust".to_owned(),
            description: description.clone(),
        }
        .validate()
        .expect("valid optional description");
        assert_eq!(actual.description, description);
    }
}
