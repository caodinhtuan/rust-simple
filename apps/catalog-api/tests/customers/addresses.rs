use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::common::TestApp;

async fn request(
    router: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> Response {
    let mut builder = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    router
        .clone()
        .oneshot(builder.body(body).expect("request"))
        .await
        .expect("response")
}

async fn json_body(response: Response) -> Value {
    serde_json::from_slice(
        &to_bytes(response.into_body(), 32 * 1024)
            .await
            .expect("body"),
    )
    .expect("JSON")
}

#[tokio::test]
async fn customers_normalize_email_and_addresses_are_scoped_to_their_owner() {
    let app = TestApp::new().await;
    let first = request(
        &app.router,
        "POST",
        "/api/v1/customers",
        Some(json!({
            "email":"  TuAN@example.com ", "full_name":" Tuấn ", "status":"active"
        })),
    )
    .await;
    assert_eq!(first.status(), StatusCode::CREATED);
    let first = json_body(first).await;
    assert_eq!(first["email"], "tuan@example.com");
    assert_eq!(first["full_name"], "Tuấn");
    let duplicate = request(
        &app.router,
        "POST",
        "/api/v1/customers",
        Some(json!({
            "email":"TUAN@example.com", "full_name":"Other", "status":"active"
        })),
    )
    .await;
    assert_eq!(duplicate.status(), StatusCode::CONFLICT);
    let second = request(
        &app.router,
        "POST",
        "/api/v1/customers",
        Some(json!({
            "email":"other@example.com", "full_name":"Other", "status":"active"
        })),
    )
    .await;
    assert_eq!(second.status(), StatusCode::CREATED);
    let second_id = json_body(second).await["id"].as_i64().unwrap();
    let first_id = first["id"].as_i64().unwrap();
    let missing_parent = request(
        &app.router,
        "GET",
        "/api/v1/customers/999999/addresses",
        None,
    )
    .await;
    assert_eq!(missing_parent.status(), StatusCode::NOT_FOUND);
    let details = request(
        &app.router,
        "GET",
        &format!("/api/v1/customers/{first_id}"),
        None,
    )
    .await;
    assert_eq!(details.status(), StatusCode::OK);
    let updated_customer = request(
        &app.router,
        "PUT",
        &format!("/api/v1/customers/{first_id}"),
        Some(json!({
            "email":"updated@example.test", "full_name":"Updated buyer", "status":"inactive"
        })),
    )
    .await;
    assert_eq!(updated_customer.status(), StatusCode::OK);
    let customer_list = request(
        &app.router,
        "GET",
        "/api/v1/customers?page=1&per_page=1",
        None,
    )
    .await;
    assert_eq!(json_body(customer_list).await["pagination"]["total"], 2);
    let active_customers = request(
        &app.router,
        "GET",
        "/api/v1/customers?status=active&page=1&per_page=10",
        None,
    )
    .await;
    let active_customers = json_body(active_customers).await;
    assert_eq!(active_customers["pagination"]["total"], 1);
    assert_eq!(active_customers["data"][0]["status"], "active");
    let address = json!({"recipient_name":"Tuấn", "phone":"+84 912345678", "address_line":"1 Rust St", "city":"Hanoi"});
    let created = request(
        &app.router,
        "POST",
        &format!("/api/v1/customers/{first_id}/addresses"),
        Some(address.clone()),
    )
    .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let created = json_body(created).await;
    let address_id = created["id"].as_i64().unwrap();
    let address_list = request(
        &app.router,
        "GET",
        &format!("/api/v1/customers/{first_id}/addresses?page=1&per_page=10"),
        None,
    )
    .await;
    assert_eq!(json_body(address_list).await["pagination"]["total"], 1);
    let own_update = request(&app.router, "PUT", &format!("/api/v1/customers/{first_id}/addresses/{address_id}"), Some(json!({
        "recipient_name":"Tuấn", "phone":"+84 912345678", "address_line":"Updated Road", "city":"Hanoi"
    }))).await;
    assert_eq!(own_update.status(), StatusCode::OK);
    let stolen = request(
        &app.router,
        "GET",
        &format!("/api/v1/customers/{second_id}/addresses/{address_id}"),
        None,
    )
    .await;
    assert_eq!(stolen.status(), StatusCode::NOT_FOUND);
    let wrong_owner_update = request(
        &app.router,
        "PUT",
        &format!("/api/v1/customers/{second_id}/addresses/{address_id}"),
        Some(address),
    )
    .await;
    assert_eq!(wrong_owner_update.status(), StatusCode::NOT_FOUND);
    let wrong_owner_delete = request(
        &app.router,
        "DELETE",
        &format!("/api/v1/customers/{second_id}/addresses/{address_id}"),
        None,
    )
    .await;
    assert_eq!(wrong_owner_delete.status(), StatusCode::NOT_FOUND);
    let own = request(
        &app.router,
        "GET",
        &format!("/api/v1/customers/{first_id}/addresses/{address_id}"),
        None,
    )
    .await;
    assert_eq!(own.status(), StatusCode::OK);
    let delete_customer = request(
        &app.router,
        "DELETE",
        &format!("/api/v1/customers/{first_id}"),
        None,
    )
    .await;
    assert_eq!(delete_customer.status(), StatusCode::NO_CONTENT);
    let addresses: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM customer_addresses WHERE customer_id = ?",
    )
    .bind(first_id)
    .fetch_one(&app.pool)
    .await
    .expect("cascade count");
    assert_eq!(addresses, 0);
    let other_exists: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM customers WHERE id = ?")
            .bind(second_id)
            .fetch_one(&app.pool)
            .await
            .expect("other customer count");
    assert_eq!(other_exists, 1);
    app.close().await;
}

#[tokio::test]
async fn customer_validation_reports_the_field_that_failed() {
    let app = TestApp::new().await;
    for (payload, expected_field) in [
        (
            json!({"email":"@example.com", "full_name":"Buyer", "status":"active"}),
            "email",
        ),
        (
            json!({"email":"buyer@example.com", "full_name":"   ", "status":"active"}),
            "full_name",
        ),
    ] {
        let response =
            request(&app.router, "POST", "/api/v1/customers", Some(payload))
                .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = json_body(response).await;
        assert!(body["error"]["fields"][expected_field].is_string());
    }
    app.close().await;
}
