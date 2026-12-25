//! Browser-side API latency checks with visible progress and per-route results.

use crate::{api, components::page_header::PageHeader, i18n::I18n};
use config::{MEASURED_REQUESTS, ROUTES, SLOW_THRESHOLD_MS, WARMUP_REQUESTS};
use leptos::prelude::*;
use lucide_leptos::{CircleAlert, CircleCheck, CircleX, Play};
use model::{RouteHealth, RouteResult};

mod config;
mod model;
mod runner;

/// Show an interactive, read-only latency benchmark for the configured API.
#[component]
pub(crate) fn page() -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let running = RwSignal::new(false);
    let completed = RwSignal::new(0_usize);
    let active_route = RwSignal::new(String::new());
    let results = RwSignal::new(Vec::<RouteResult>::new());
    let total_requests = ROUTES.len() * (WARMUP_REQUESTS + MEASURED_REQUESTS);

    let header_title =
        Signal::derive(move || i18n.text("ui-performance-title"));
    let header_description =
        Signal::derive(move || i18n.text("ui-performance-description"));

    view! {
      <section class=concat!(
        "flex overflow-y-auto flex-col p-4 mx-auto h-full min-h-0 rounded-2xl border max-w-10xl border-line ",
        "bg-surface shadow-[0_12px_35px_#0000000a]",
      )>
        <PageHeader title=header_title description=header_description action=().into_any() />

        <div class=concat!(
          "flex flex-wrap gap-3 justify-between items-center ",
          "p-4 mb-4 rounded-xl border border-line bg-surface-muted",
        )>
          <div class="min-w-0">
            <p class="mb-1 text-sm font-bold text-ink">{move || i18n.text("ui-performance-browser-mode")}</p>
            <p class="text-xs break-all text-muted">{api::API_BASE_URL}</p>
          </div>
          <button
            class=concat!(
              "inline-flex gap-2 items-center py-2.5 px-4 text-sm font-semibold text-white rounded-lg transition ",
              "cursor-pointer hover:opacity-90 disabled:cursor-wait shrink-0 bg-accent disabled:opacity-55",
            )
            type="button"
            disabled=running
            on:click=move |_| runner::start_benchmark(running, completed, active_route, results, i18n)
          >
            <Play size=16 />
            {move || {
              if running.get() { i18n.text("ui-performance-running") } else { i18n.text("ui-performance-run") }
            }}
          </button>
        </div>

        <p class="py-3 px-3.5 mb-4 text-xs leading-5 rounded-lg border border-accent/30 bg-accent-soft text-accent">
          {move || i18n.text("ui-performance-note")}
        </p>

        <Show when=move || running.get()>
          <section class="p-4 mb-4 rounded-xl border border-line bg-surface" aria-live="polite">
            <div class="flex gap-3 justify-between items-center mb-2 text-xs font-semibold text-secondary">
              <span>{move || i18n.text("ui-performance-progress")}</span>
              <span>{move || format!("{} / {total_requests}", completed.get())}</span>
            </div>
            <div
              class="overflow-hidden h-2 rounded-full bg-surface-muted"
              role="progressbar"
              aria-valuemin="0"
              aria-valuemax=total_requests.to_string()
              aria-valuenow=move || completed.get().to_string()
              aria-label=move || i18n.text("ui-performance-progress")
            >
              <div
                class="h-full rounded-full duration-200 bg-accent transition-[width]"
                style:width=move || { format!("{}%", completed.get() * 100 / total_requests) }
              ></div>
            </div>
            <p class="mt-2 text-xs truncate text-muted">{move || active_route.get()}</p>
          </section>
        </Show>

        <Show when=move || !results.get().is_empty()>
          <section
            class="overflow-auto flex-1 min-h-0 rounded-xl border border-line"
            aria-label=move || i18n.text("ui-performance-results")
          >
            <table class="w-full text-xs text-left border-collapse min-w-[840px]">
              <thead class="sticky top-0 font-bold tracking-wide uppercase bg-surface-muted text-[10px] text-muted">
                <tr>
                  <th class="py-3 px-3">{move || i18n.text("ui-performance-endpoint")}</th>
                  <th class="py-3 px-3">{move || i18n.text("ui-performance-status")}</th>
                  <th class="py-3 px-3">{move || i18n.text("ui-performance-samples")}</th>
                  <th class="py-3 px-3">{move || i18n.text("ui-performance-median")}</th>
                  <th class="py-3 px-3">{move || i18n.text("ui-performance-range")}</th>
                  <th class="py-3 px-3">{move || i18n.text("ui-performance-payload")}</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-line">
                <For
                  each=move || results.get()
                  key=|result| result.path
                  children=move |result| {
                    let status_i18n = i18n;
                    let has_error = result.error.is_some();
                    let health = route_health(&result);
                    view! {
                      <tr class="align-top text-secondary">
                        <td class="py-3 px-3">
                          <p class="font-semibold text-ink">{move || status_i18n.text(result.label)}</p>
                          <code class="break-all text-[10px] text-muted">{result.path}</code>
                          <Show when=move || has_error>
                            <p class="mt-1 text-[10px] text-error">
                              {move || status_i18n.text("ui-performance-request-failed")}
                            </p>
                          </Show>
                        </td>
                        <td class="py-3 px-3">
                          {move || match health {
                            RouteHealth::Ok => {
                              view! {
                                <span class=concat!(
                                  "inline-flex gap-1.5 items-center py-1 px-2.5 font-semibold rounded-full ",
                                  "bg-success-bg text-success-text",
                                )>
                                  <CircleCheck size=14 />
                                  {status_i18n.text("ui-performance-status-ok")}
                                </span>
                              }
                                .into_any()
                            }
                            RouteHealth::Slow => {
                              view! {
                                <span class=concat!(
                                  "inline-flex gap-1.5 items-center py-1 px-2.5 font-semibold rounded-full ",
                                  "bg-error-bg text-error",
                                )>
                                  <CircleAlert size=14 />
                                  {status_i18n.text("ui-performance-status-slow")}
                                </span>
                              }
                                .into_any()
                            }
                            RouteHealth::Failed => {
                              view! {
                                <span class=concat!(
                                  "inline-flex gap-1.5 items-center py-1 px-2.5 font-semibold rounded-full ",
                                  "bg-error-bg text-error",
                                )>
                                  <CircleX size=14 />
                                  {status_i18n.text("ui-performance-status-failed")}
                                </span>
                              }
                                .into_any()
                            }
                          }}
                        </td>
                        <td class="py-3 px-3">{format!("{} / {MEASURED_REQUESTS}", result.successful_requests)}</td>
                        <td class="py-3 px-3 font-semibold text-ink">{format_duration(result.median_ms)}</td>
                        <td class="py-3 px-3">
                          {format!("{} – {}", format_duration(result.minimum_ms), format_duration(result.maximum_ms))}
                        </td>
                        <td class="py-3 px-3">{format_bytes(result.response_bytes)}</td>
                      </tr>
                    }
                  }
                />
              </tbody>
            </table>
          </section>
        </Show>

        <Show when=move || !running.get() && results.get().is_empty()>
          <div class=concat!(
            "grid flex-1 place-items-center p-6 text-center rounded-xl border border-dashed min-h-32 border-line ",
            "bg-surface-muted/50",
          )>
            <p class="text-sm text-muted">{move || i18n.text("ui-performance-empty")}</p>
          </div>
        </Show>
      </section>
    }
}

/// Run a warm-up and a fixed number of GET samples for each safe read endpoint.
fn route_health(result: &RouteResult) -> RouteHealth {
    if result.error.is_some() || result.successful_requests != MEASURED_REQUESTS
    {
        RouteHealth::Failed
    } else if result
        .median_ms
        .is_some_and(|median| median >= SLOW_THRESHOLD_MS)
    {
        RouteHealth::Slow
    } else {
        RouteHealth::Ok
    }
}

fn format_duration(value: Option<f64>) -> String {
    value.map_or_else(
        || "—".to_owned(),
        |milliseconds| format!("{milliseconds:.2} ms"),
    )
}

fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    }
}
