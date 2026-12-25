//! User-triggered source execution against the Rust Playground or local API.

use super::model::{ChapterOutput, RunAllOutput};
use crate::{api, i18n::I18n};
use gloo_net::http::Request;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};

const MAX_SOURCE_BYTES: usize = 100_000;
const PLAYGROUND_URL: &str = "https://play.rust-lang.org/execute";

pub(super) fn run_source(
    code: String,
    run_output: RwSignal<String>,
    running: RwSignal<bool>,
    i18n: I18n,
) {
    if code.len() > MAX_SOURCE_BYTES {
        run_output.set(i18n.text("ui-source-too-large"));
        return;
    }

    run_output.set(i18n.text("ui-source-sending"));
    running.set(true);

    spawn_local(async move {
        let result = run_playground(&code, i18n).await;

        run_output.set(result.unwrap_or_else(|error| {
            i18n.text_with_args("ui-source-run-failed", &[("error", error)])
        }));
        running.set(false);
    });
}

pub(super) fn run_book_chapter(
    number: u8,
    source_code: String,
    is_dirty: bool,
    run_output: RwSignal<String>,
    running: RwSignal<bool>,
    i18n: I18n,
) {
    if source_code.len() > MAX_SOURCE_BYTES {
        run_output.set(i18n.text("ui-source-too-large"));
        return;
    }
    run_output.set(i18n.text_with_args(
        "ui-source-running-chapter",
        &[("number", number.to_string())],
    ));
    running.set(true);

    spawn_local(async move {
        let path = if is_dirty {
            format!("/learning/chapters/{number}/run-edited")
        } else {
            format!("/learning/chapters/{number}/run")
        };
        let api_result = if is_dirty {
            api::post_action::<_, ChapterOutput>(
                &path,
                &json!({ "source": source_code.clone() }),
            )
            .await
        } else {
            api::post_action_empty::<ChapterOutput>(&path).await
        };
        let output = match api_result {
            Ok(result) => i18n.text_with_args(
                "ui-source-chapter-output",
                &[
                    ("number", result.number.to_string()),
                    ("title", result.title),
                    ("output", result.output),
                ],
            ),
            Err(api_error) => match run_playground(&source_code, i18n).await {
                Ok(playground_output) => {
                    let notice = i18n.text_with_args(
                        "ui-source-chapter-api-fallback",
                        &[("error", api_error)],
                    );
                    format!("{notice}\n\n{playground_output}")
                }
                Err(playground_error) => i18n.text_with_args(
                    "ui-source-chapter-fallback-failed",
                    &[
                        ("api_error", api_error),
                        ("playground_error", playground_error),
                    ],
                ),
            },
        };
        run_output.set(output);
        running.set(false);
    });
}

pub(super) fn run_all_chapters(
    run_output: RwSignal<String>,
    running: RwSignal<bool>,
    i18n: I18n,
) {
    run_output.set(i18n.text("ui-source-running-all"));
    running.set(true);

    spawn_local(async move {
        let result = api::post_action::<_, RunAllOutput>(
            "/learning/chapters/run-all",
            &json!({}),
        )
        .await;
        run_output.set(match result {
            Ok(result) => i18n.text_with_args(
                "ui-source-all-output",
                &[
                    ("count", result.chapters_run.to_string()),
                    ("output", result.output),
                ],
            ),
            Err(error) => {
                i18n.text_with_args("ui-source-all-failed", &[("error", error)])
            }
        });
        running.set(false);
    });
}

async fn run_playground(code: &str, i18n: I18n) -> Result<String, String> {
    if code.len() > MAX_SOURCE_BYTES {
        return Err(i18n.text("ui-source-too-large"));
    }
    let payload = json!({
        "channel": "stable",
        "mode": "debug",
        "edition": "2024",
        "crateType": "bin",
        "tests": false,
        "backtrace": false,
        "code": code,
    });
    let request =
        Request::post(PLAYGROUND_URL)
            .json(&payload)
            .map_err(|error| {
                i18n.text_with_args(
                    "ui-source-prepare-failed",
                    &[("error", error.to_string())],
                )
            })?;
    let response = request.send().await.map_err(|error| {
        i18n.text_with_args(
            "ui-source-connect-failed",
            &[("error", error.to_string())],
        )
    })?;
    let status = response.status();
    let body = response.text().await.map_err(|error| {
        i18n.text_with_args(
            "ui-source-read-failed",
            &[("error", error.to_string())],
        )
    })?;
    if !(200..300).contains(&status) {
        return Err(i18n.text_with_args(
            "ui-source-run-http",
            &[("status", status.to_string()), ("body", body)],
        ));
    }
    Ok(format_playground_result(&body, i18n))
}

fn format_playground_result(body: &str, i18n: I18n) -> String {
    let Ok(result) = serde_json::from_str::<Value>(body) else {
        return body.to_owned();
    };

    let mut sections = Vec::new();
    if let Some(code) = result.get("exitCode").and_then(Value::as_i64) {
        sections.push(i18n.text_with_args(
            "ui-source-exit-code",
            &[("code", code.to_string())],
        ));
    }
    if let Some(stdout) = result.get("stdout").and_then(Value::as_str)
        && !stdout.is_empty()
    {
        sections.push(i18n.text_with_args(
            "ui-source-stdout",
            &[("output", stdout.to_owned())],
        ));
    }
    if let Some(stderr) = result.get("stderr").and_then(Value::as_str)
        && !stderr.is_empty()
    {
        sections.push(i18n.text_with_args(
            "ui-source-stderr",
            &[("output", stderr.to_owned())],
        ));
    }
    if sections.is_empty() {
        serde_json::to_string_pretty(&result)
            .unwrap_or_else(|_| body.to_owned())
    } else {
        sections.join("\n\n")
    }
}
