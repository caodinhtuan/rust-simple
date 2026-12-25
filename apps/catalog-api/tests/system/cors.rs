use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use tower::ServiceExt;

use crate::common::TestApp;

#[tokio::test]
async fn explicit_origin_list_allows_both_local_hosts_but_not_other_origins() {
    let app = TestApp::new().await;
    let origins = catalog_api::shared::cors::parse_origins(
        "http://127.0.0.1:8080,http://localhost:8080",
    )
    .unwrap();
    let router = catalog_api::app_with_cors_origin(app.pool.clone(), origins);
    for origin in [
        "http://127.0.0.1:8080",
        "http://localhost:8080",
        "https://untrusted.example",
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("OPTIONS")
                    .uri("/api/v1/categories")
                    .header(header::ORIGIN, origin)
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                    .header(
                        header::ACCESS_CONTROL_REQUEST_HEADERS,
                        "content-type",
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        if origin == "https://untrusted.example" {
            assert!(
                !response
                    .headers()
                    .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            );
        } else {
            assert_eq!(
                response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
                origin
            );
        }
    }
    drop(router);
    app.close().await;
}

#[tokio::test]
async fn browser_preflight_allows_quantity_patch_from_configured_frontend_origin()
 {
    let app = TestApp::new().await;
    let response = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .method("OPTIONS")
                .uri("/api/v1/orders/1/items/1")
                .header(header::ORIGIN, "http://127.0.0.1:8080")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "PATCH")
                .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
                .body(Body::empty())
                .expect("build preflight request"),
        )
        .await
        .expect("preflight response");

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "http://127.0.0.1:8080"
    );
    assert!(
        response.headers()[header::ACCESS_CONTROL_ALLOW_METHODS]
            .to_str()
            .unwrap()
            .split(',')
            .any(|method| method.trim() == "PATCH")
    );
    assert!(
        response
            .headers()
            .contains_key(header::ACCESS_CONTROL_ALLOW_HEADERS)
    );
    app.close().await;
}

#[tokio::test]
async fn cors_does_not_allow_an_unconfigured_origin() {
    let app = TestApp::new().await;
    let response = app
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/health")
                .header(header::ORIGIN, "https://untrusted.example")
                .body(Body::empty())
                .expect("build request"),
        )
        .await
        .expect("health response");

    assert_eq!(response.status(), StatusCode::OK);
    assert_ne!(
        response.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "https://untrusted.example"
    );
    app.close().await;
}
