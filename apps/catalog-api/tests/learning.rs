mod common;

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use common::TestApp;
use serde_json::{Value, json};
use tower::ServiceExt;

#[tokio::test]
async fn chapter_list_matches_the_shared_rust_book_registry() {
    let test_app = TestApp::new().await;
    let response = test_app
        .router
        .clone()
        .oneshot(
            Request::get("/api/v1/learning/chapters")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("router response");

    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 16 * 1024)
        .await
        .expect("read response");
    let chapters: Value =
        serde_json::from_slice(&bytes).expect("JSON response");
    assert_eq!(chapters.as_array().expect("chapter list").len(), 24);
    assert_eq!(chapters[0]["number"], 1);
    assert_eq!(chapters[23]["number"], 24);
    test_app.close().await;
}

#[tokio::test]
async fn chapter_seventeen_runs_outside_the_api_runtime() {
    let test_app = TestApp::new().await;
    let response = test_app
        .router
        .clone()
        .oneshot(
            Request::post("/api/v1/learning/chapters/17/run")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("router response");

    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 16 * 1024)
        .await
        .expect("read response");
    let result: Value = serde_json::from_slice(&bytes).expect("JSON response");
    assert_eq!(result["number"], 17);
    assert!(result["output"].as_str().unwrap().contains("async channel"));
    test_app.close().await;
}

/// The API allows two concurrent sandbox builds; serialize the tests that
/// compile edited sources so they never race into a 409 Conflict.
static SANDBOX: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn send(
    test_app: &TestApp,
    request: Request<Body>,
) -> (StatusCode, Value) {
    let response = test_app
        .router
        .clone()
        .oneshot(request)
        .await
        .expect("router response");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 64 * 1024)
        .await
        .expect("read response");
    (
        status,
        serde_json::from_slice(&bytes).expect("JSON response"),
    )
}

async fn run_edited(
    test_app: &TestApp,
    chapter: &str,
    source: &str,
) -> (StatusCode, Value) {
    let request = Request::post(format!(
        "/api/v1/learning/chapters/{chapter}/run-edited"
    ))
    .header("content-type", "application/json")
    .body(Body::from(json!({ "source": source }).to_string()))
    .expect("request");
    send(test_app, request).await
}

#[tokio::test]
async fn edited_chapter_runs_the_source_submitted_by_the_editor() {
    let _sandbox = SANDBOX.lock().await;
    let test_app = TestApp::new().await;
    let source = r#"pub(super) fn getting_started(output: &mut dyn Write) -> SampleResult {
    writeln!(output, "Editor version executed")?;
    Ok(())
}"#;
    let response = test_app
        .router
        .clone()
        .oneshot(
            Request::post("/api/v1/learning/chapters/1/run-edited")
                .header("content-type", "application/json")
                .body(Body::from(json!({"source": source}).to_string()))
                .expect("request"),
        )
        .await
        .expect("router response");

    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 16 * 1024)
        .await
        .expect("read response");
    let result: Value = serde_json::from_slice(&bytes).expect("JSON response");
    assert!(
        result["output"]
            .as_str()
            .unwrap()
            .contains("Editor version executed"),
        "unexpected chapter output: {}",
        result["output"]
    );
    test_app.close().await;
}

#[tokio::test]
async fn chapter_source_returns_only_the_selected_sample_function() {
    let test_app = TestApp::new().await;
    let response = test_app
        .router
        .clone()
        .oneshot(
            Request::get("/api/v1/learning/chapters/12/source")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("router response");

    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 16 * 1024)
        .await
        .expect("read response");
    let source: Value = serde_json::from_slice(&bytes).expect("JSON response");
    assert_eq!(source["source_function"], "io_project");
    assert!(source["source"].as_str().unwrap().contains("fn io_project"));
    assert!(
        !source["source"]
            .as_str()
            .unwrap()
            .contains("fn getting_started")
    );
    test_app.close().await;
}

#[tokio::test]
async fn run_all_executes_the_same_twenty_four_chapters_as_the_cli() {
    let test_app = TestApp::new().await;
    let response = test_app
        .router
        .clone()
        .oneshot(
            Request::post("/api/v1/learning/chapters/run-all")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("router response");

    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 64 * 1024)
        .await
        .expect("read response");
    let result: Value = serde_json::from_slice(&bytes).expect("JSON response");
    assert_eq!(result["chapters_run"], 24);
    assert!(result["output"].as_str().unwrap().contains("CHAPTER [24]"));
    test_app.close().await;
}

#[tokio::test]
async fn unknown_chapter_returns_not_found() {
    let test_app = TestApp::new().await;
    let response = test_app
        .router
        .clone()
        .oneshot(
            Request::post("/api/v1/learning/chapters/25/run")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("router response");

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let bytes = to_bytes(response.into_body(), 4 * 1024)
        .await
        .expect("read response");
    let result: Value = serde_json::from_slice(&bytes).expect("JSON response");
    assert_eq!(
        result,
        json!({"error": {"code": "not_found", "message": "Record not found"}})
    );
    test_app.close().await;
}

#[tokio::test]
async fn invalid_or_unknown_chapters_are_rejected_on_every_endpoint() {
    let test_app = TestApp::new().await;
    for (request, status) in [
        (
            Request::get("/api/v1/learning/chapters/99/source"),
            StatusCode::NOT_FOUND,
        ),
        (
            Request::get("/api/v1/learning/chapters/abc/source"),
            StatusCode::BAD_REQUEST,
        ),
        (
            Request::post("/api/v1/learning/chapters/abc/run"),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let request = request.body(Body::empty()).expect("request");
        let uri = request.uri().clone();
        assert_eq!(send(&test_app, request).await.0, status, "{uri}");
    }
    assert_eq!(
        run_edited(&test_app, "99", "fn x() {}").await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        run_edited(&test_app, "abc", "fn x() {}").await.0,
        StatusCode::BAD_REQUEST
    );
    test_app.close().await;
}

#[tokio::test]
async fn edited_source_is_validated_before_it_reaches_the_sandbox() {
    let test_app = TestApp::new().await;
    let oversized = "x".repeat(100_001);
    assert_eq!(
        run_edited(&test_app, "1", &oversized).await.0,
        StatusCode::PAYLOAD_TOO_LARGE
    );

    let (status, body) = run_edited(&test_app, "1", "not rust {").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body.to_string().contains("Invalid Rust function"), "{body}");

    let renamed = "pub(super) fn renamed(output: &mut dyn Write) -> SampleResult { Ok(()) }";
    let (status, body) = run_edited(&test_app, "1", renamed).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        body.to_string().contains("Function name does not match"),
        "{body}"
    );
    test_app.close().await;
}

#[tokio::test]
async fn unchanged_source_runs_the_trusted_chapter_without_a_sandbox() {
    let test_app = TestApp::new().await;
    let (status, chapter) = send(
        &test_app,
        Request::get("/api/v1/learning/chapters/1/source")
            .body(Body::empty())
            .expect("request"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let source = chapter["source"].as_str().expect("chapter source");
    let (status, result) = run_edited(&test_app, "1", source).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["number"], 1);
    assert!(
        result["output"].as_str().unwrap().contains("Hello, Rust!"),
        "{result}"
    );
    test_app.close().await;
}

#[tokio::test]
async fn edited_source_that_does_not_compile_returns_the_diagnostics() {
    let _sandbox = SANDBOX.lock().await;
    let test_app = TestApp::new().await;
    let source = r#"pub(super) fn getting_started(output: &mut dyn Write) -> SampleResult {
    let missing: u8 = "not a number";
    writeln!(output, "{missing}")?;
    Ok(())
}"#;
    let (status, result) = run_edited(&test_app, "1", source).await;
    assert_eq!(status, StatusCode::OK);
    let output = result["output"].as_str().expect("chapter output");
    assert!(output.starts_with("Compilation failed:"), "{output}");
    assert!(output.contains("mismatched types"), "{output}");
    test_app.close().await;
}

#[tokio::test]
async fn edited_source_that_fails_at_runtime_reports_an_internal_error() {
    let _sandbox = SANDBOX.lock().await;
    let test_app = TestApp::new().await;
    let source = r#"pub(super) fn getting_started(_output: &mut dyn Write) -> SampleResult {
    Err("edited chapter failed on purpose".into())
}"#;
    let (status, result) = run_edited(&test_app, "1", source).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{result}");
    test_app.close().await;
}
