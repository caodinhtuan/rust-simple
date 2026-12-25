//! Browser request execution and timing aggregation for the benchmark.

use super::config::{MEASURED_REQUESTS, ROUTES, WARMUP_REQUESTS};
use super::model::RouteResult;
use crate::{api, i18n::I18n};
use gloo_net::http::Request;
use leptos::prelude::*;
use leptos::task::spawn_local;

pub(super) fn start_benchmark(
    running: RwSignal<bool>,
    completed: RwSignal<usize>,
    active_route: RwSignal<String>,
    results: RwSignal<Vec<RouteResult>>,
    i18n: I18n,
) {
    running.set(true);
    completed.set(0);
    active_route.set(String::new());
    results.set(Vec::new());

    spawn_local(async move {
        for route in ROUTES {
            let mut timings = Vec::with_capacity(MEASURED_REQUESTS);
            let mut bytes = 0_usize;
            let mut error = None;
            let request_count = WARMUP_REQUESTS + MEASURED_REQUESTS;

            for request_index in 0..request_count {
                active_route.set(format!(
                    "{} · {}/{}",
                    i18n.text(route.label),
                    request_index + 1,
                    request_count
                ));
                let started = now_ms();
                match Request::get(&api::url(route.path)).send().await {
                    Ok(response) => {
                        let status = response.status();
                        match response.text().await {
                            Ok(body) if (200..300).contains(&status) => {
                                if request_index >= WARMUP_REQUESTS {
                                    timings.push(now_ms() - started);
                                    bytes = body.len();
                                }
                            }
                            Ok(_) => error = Some(format!("HTTP {status}")),
                            Err(fetch_error) => {
                                error = Some(fetch_error.to_string())
                            }
                        }
                    }
                    Err(fetch_error) => error = Some(fetch_error.to_string()),
                }
                completed.update(|count| *count += 1);
            }

            results.update(|all_results| {
                all_results.push(RouteResult {
                    label: route.label,
                    path: route.path,
                    successful_requests: timings.len(),
                    median_ms: median(&timings),
                    minimum_ms: timings.iter().copied().reduce(f64::min),
                    maximum_ms: timings.iter().copied().reduce(f64::max),
                    response_bytes: bytes,
                    error,
                });
            });
        }
        active_route.set(String::new());
        running.set(false);
    });
}

fn now_ms() -> f64 {
    web_sys::window()
        .and_then(|window| window.performance())
        .map_or_else(js_sys::Date::now, |performance| performance.now())
}

fn median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let middle = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        Some((sorted[middle - 1] + sorted[middle]) / 2.0)
    } else {
        Some(sorted[middle])
    }
}
