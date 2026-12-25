/// Swagger uses operation IDs as state keys, so IDs must be unique across resources.
pub fn assign_operation_ids(document: &mut utoipa::openapi::OpenApi) {
    let mut counts = std::collections::HashMap::new();
    for item in document.paths.paths.values() {
        for operation in [
            &item.get,
            &item.post,
            &item.put,
            &item.delete,
            &item.patch,
            &item.head,
            &item.options,
            &item.trace,
        ]
        .into_iter()
        .flatten()
        {
            if let Some(id) = &operation.operation_id {
                *counts.entry(id.clone()).or_insert(0) += 1;
            }
        }
    }
    for (path, item) in &mut document.paths.paths {
        for (method, operation) in [
            ("get", &mut item.get),
            ("post", &mut item.post),
            ("put", &mut item.put),
            ("delete", &mut item.delete),
            ("patch", &mut item.patch),
            ("head", &mut item.head),
            ("options", &mut item.options),
            ("trace", &mut item.trace),
        ] {
            if let Some(operation) = operation
                && operation
                    .operation_id
                    .as_ref()
                    .is_none_or(|id| counts.get(id).copied().unwrap_or(0) > 1)
            {
                operation.operation_id = Some(format!("{method}:{path}"));
            }
        }
    }
}

#[cfg(all(test, any(feature = "sqlite", feature = "postgres")))]
mod tests {
    #[test]
    fn operation_ids_are_unique_in_served_document() {
        #[cfg(feature = "sqlite")]
        let document = crate::v1::api_docs::openapi();
        #[cfg(all(feature = "postgres", not(feature = "sqlite")))]
        let document = crate::v2::api_docs::openapi();
        let json = serde_json::to_value(document).unwrap();
        let mut ids = std::collections::HashSet::new();
        for item in json["paths"].as_object().unwrap().values() {
            for operation in item.as_object().unwrap().values() {
                if let Some(id) = operation.get("operationId") {
                    assert!(
                        ids.insert(id.as_str().unwrap().to_owned()),
                        "duplicate {id}"
                    );
                }
            }
        }
        assert!(!ids.is_empty());
    }
}
