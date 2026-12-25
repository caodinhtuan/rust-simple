use axum::{Router, body::Body, http::Request, response::Response};
use serde_json::Value;
use std::collections::HashSet;
use tower::ServiceExt;

use crate::common::TestApp;

async fn get(router: &Router, uri: &str) -> Response {
    router
        .clone()
        .oneshot(
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .expect("GET request"),
        )
        .await
        .expect("response")
}

async fn read_json(response: Response) -> Value {
    let bytes = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .expect("bounded JSON response");
    serde_json::from_slice(&bytes).expect("JSON response")
}

#[tokio::test]
async fn openapi_spec_documents_crud_paths_schemas_and_error_contract() {
    let test_app = TestApp::new().await;
    let response = get(&test_app.router, "/api-docs/openapi.json").await;
    assert_eq!(response.status(), axum::http::StatusCode::OK);
    let document = read_json(response).await;

    for path in [
        "/health",
        "/api/v1/categories",
        "/api/v1/categories/{id}",
        "/api/v1/products",
        "/api/v1/products/{id}",
        "/api/v1/brands",
        "/api/v1/brands/{id}",
        "/api/v1/tags",
        "/api/v1/tags/{id}",
        "/api/v1/products/{id}/tags",
        "/api/v1/customers",
        "/api/v1/customers/{id}",
        "/api/v1/customers/{id}/addresses",
        "/api/v1/customers/{customer_id}/addresses/{id}",
        "/api/v1/warehouses",
        "/api/v1/warehouses/{id}",
        "/api/v1/warehouses/{id}/inventory",
        "/api/v1/warehouses/{id}/inventory-adjustments",
        "/api/v1/warehouses/{id}/movements",
        "/api/v1/orders",
        "/api/v1/orders/{id}",
        "/api/v1/orders/{id}/confirm",
        "/api/v1/orders/{id}/cancel",
    ] {
        assert!(document["paths"][path].is_object(), "missing path {path}");
    }
    assert_eq!(
        document["paths"]["/api/v1/categories"]["get"]["tags"][0],
        "categories"
    );
    assert_eq!(
        document["paths"]["/api/v1/categories"]["get"]["operationId"],
        "listCategories"
    );
    assert_eq!(
        document["paths"]["/api/v1/brands"]["get"]["operationId"],
        "list_brands"
    );
    let mut operation_ids = HashSet::new();
    for path_item in document["paths"].as_object().unwrap().values() {
        for method in ["get", "post", "put", "delete", "patch"] {
            if let Some(operation_id) =
                path_item[method]["operationId"].as_str()
            {
                assert!(
                    operation_ids.insert(operation_id),
                    "duplicate OpenAPI operationId: {operation_id}"
                );
            }
        }
    }
    for schema in [
        "CategoryInput",
        "CategoryResponse",
        "ProductInput",
        "ProductResponse",
        "NamedInput",
        "NamedRow",
        "ReplaceTags",
        "TagView",
        "CustomerInput",
        "Customer",
        "CustomerPage",
        "AddressInput",
        "Address",
        "AddressPage",
        "WarehouseInput",
        "Warehouse",
        "WarehousePage",
        "AdjustmentInput",
        "Balance",
        "Movement",
        "CreateOrderInput",
        "OrderDetail",
        "OrderItem",
        "ProductStatus",
        "ApiErrorResponse",
        "PaginationMeta",
    ] {
        assert!(
            document["components"]["schemas"][schema].is_object(),
            "missing schema {schema}"
        );
    }
    assert!(
        document["paths"]["/api/v1/products"]["get"]["parameters"]
            .as_array()
            .is_some_and(|parameters| parameters
                .iter()
                .any(|parameter| parameter["name"] == "q"))
    );
    for status in ["200", "400", "404", "409", "422", "500"] {
        assert!(
            document["paths"]["/api/v1/products/{id}"]["put"]["responses"]
                [status]
                .is_object(),
            "missing PUT response {status}"
        );
    }
    for path in ["/api/v1/orders/{id}/confirm", "/api/v1/orders/{id}/cancel"] {
        for status in ["200", "404", "409", "503"] {
            assert!(
                document["paths"][path]["post"]["responses"][status]
                    .is_object(),
                "missing {status} response for {path}"
            );
        }
    }
    for status in ["200", "201", "404", "409", "422", "503"] {
        assert!(
            document["paths"]["/api/v1/warehouses/{id}/inventory-adjustments"]
                ["post"]["responses"][status]
                .is_object()
        );
    }
    test_app.close().await;
}

#[tokio::test]
async fn swagger_docs_entry_is_available() {
    let test_app = TestApp::new().await;
    let response = get(&test_app.router, "/docs").await;
    assert!(
        response.status().is_success() || response.status().is_redirection(),
        "Swagger UI returned {}",
        response.status()
    );
    let ui_page = get(&test_app.router, "/docs/").await;
    assert_eq!(ui_page.status(), axum::http::StatusCode::OK);
    test_app.close().await;
}
