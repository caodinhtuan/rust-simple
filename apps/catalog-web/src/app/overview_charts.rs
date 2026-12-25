//! Dashboard charts for order lifecycle, product status, warehouses, and stock.

use crate::api;
use crate::formatting::DisplayFormat;
use crate::i18n::I18n;
use crate::models::{DashboardSummary, Metric as ChartRow};
use leptos::prelude::*;
use leptos::task::spawn_local;
use lucide_leptos::RefreshCw;

#[component]
pub(super) fn overview_charts(
    error: RwSignal<String>,
    loading: RwSignal<bool>,
    refresh: ReadSignal<u64>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let orders = RwSignal::new(Vec::<ChartRow>::new());
    let products = RwSignal::new(Vec::<ChartRow>::new());
    let warehouses = RwSignal::new(Vec::<ChartRow>::new());
    let stock = RwSignal::new(Vec::<ChartRow>::new());
    let scope = StoredValue::new(crate::request_scope::RequestScope::new());
    Effect::new(move |_| {
        refresh.track();
        load_charts(orders, products, warehouses, stock, loading, error, scope);
    });

    view! {
      <section class="space-y-4 min-w-0" aria-label=move || i18n.text("ui-overview-charts")>
        <header class="flex flex-wrap gap-3 justify-between items-end">
          <div>
            <p class="mb-1 font-extrabold text-blue-500 uppercase text-[11px] tracking-[.14em]">
              {move || i18n.text("ui-analytics")}
            </p>
            <h2 class="m-0 text-xl font-bold text-ink">{move || i18n.text("ui-overview-charts")}</h2>
            <p class="mt-1 mb-0 text-sm text-muted">{move || i18n.text("ui-overview-charts-description")}</p>
          </div>
          <button
            type="button"
            class=concat!(
              "inline-flex gap-2 items-center py-2 px-4 text-sm font-semibold rounded-lg border transition ",
              "cursor-pointer hover:border-blue-400 hover:shadow-sm hover:-translate-y-0.5 disabled:opacity-60 ",
              "disabled:cursor-wait border-line bg-surface text-ink",
            )
            disabled=loading
            on:click=move |_| load_charts(orders, products, warehouses, stock, loading, error, scope)
          >
            <RefreshCw size=16 />
            {move || i18n.text("ui-refresh")}
          </button>
        </header>
        <div class="grid grid-cols-2 gap-4 min-w-0 max-[900px]:grid-cols-1">
          <Chart
            title="ui-chart-orders"
            kind="donut"
            rows=orders.read_only()
            color="bg-blue-500"
            loading=loading.read_only()
            failed=Signal::derive(move || !error.get().is_empty())
          />
          <Chart
            title="ui-chart-products"
            kind="bars"
            rows=products.read_only()
            color="bg-violet-500"
            loading=loading.read_only()
            failed=Signal::derive(move || !error.get().is_empty())
          />
          <Chart
            title="ui-chart-warehouses"
            kind="tiles"
            rows=warehouses.read_only()
            color="bg-amber-500"
            loading=loading.read_only()
            failed=Signal::derive(move || !error.get().is_empty())
          />
          <Chart
            title="ui-chart-stock"
            kind="columns"
            rows=stock.read_only()
            color="bg-emerald-500"
            loading=loading.read_only()
            failed=Signal::derive(move || !error.get().is_empty())
          />
        </div>

      </section>
    }
}

/// Refresh summary metrics while retaining the last successful snapshot.
fn load_charts(
    orders: RwSignal<Vec<ChartRow>>,
    products: RwSignal<Vec<ChartRow>>,
    warehouses: RwSignal<Vec<ChartRow>>,
    stock: RwSignal<Vec<ChartRow>>,
    loading: RwSignal<bool>,
    error: RwSignal<String>,
    scope: StoredValue<crate::request_scope::RequestScope>,
) {
    let ticket = scope.get_value().begin();
    loading.set(true);
    error.set(String::new());
    spawn_local(async move {
        let response = api::get_for_scope::<DashboardSummary>(
            "/dashboard/summary",
            &ticket,
        )
        .await;
        if !ticket.is_current() {
            return;
        }
        match response {
            Ok(result) => {
                orders.set(result.orders);
                products.set(result.products);
                warehouses.set(result.warehouses);
                stock.set(result.stock);
            }
            Err(message) => error.set(message),
        }
        loading.set(false);
    });
}

#[component]
fn chart(
    title: &'static str,
    kind: &'static str,
    rows: ReadSignal<Vec<ChartRow>>,
    color: &'static str,
    loading: ReadSignal<bool>,
    failed: Signal<bool>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let maximum = move || {
        rows.with(|items| {
            items.iter().map(|item| item.value).max().unwrap_or(0)
        })
    };
    let total = move || {
        rows.with(|items| items.iter().map(|item| item.value).sum::<i64>())
    };
    let donut_style = move || donut_gradient(&rows.get());

    view! {
      <article class=concat!(
        "p-3 min-w-0 rounded-2xl border shadow-sm transition duration-200 hover:shadow-lg hover:-translate-y-0.5 ",
        "group border-line bg-surface",
      )>
        <h3 class="mb-5 text-sm font-bold text-ink">{move || i18n.text(title)}</h3>
        <Show when=move || loading.get()>
          <p class="text-sm animate-pulse text-muted" role="status">
            {move || i18n.text("ui-chart-loading")}
          </p>
        </Show>
        <Show when=move || { !loading.get() && !failed.get() && rows.with(|items| items.is_empty()) }>
          <p class="text-sm text-muted">{move || i18n.text("ui-chart-empty")}</p>
        </Show>

        <Show when=move || kind == "donut" && !rows.with(|items| items.is_empty())>
          <div class="flex flex-wrap gap-8 justify-center items-center py-2">
            <div
              class=concat!(
                "grid relative place-items-center rounded-full transition-transform duration-500 ",
                "group-hover:rotate-6 size-40 shrink-0",
              )
              style=move || format!("background: {}", donut_style())
            >
              <div class="grid place-content-center text-center rounded-full shadow-inner size-28 bg-surface">
                <span class="text-2xl font-extrabold tabular-nums text-ink">
                  {move || DisplayFormat::new(&i18n.locale()).integer(total())}
                </span>
                <span class="text-xs text-muted">{move || i18n.text("ui-chart-total")}</span>
              </div>
            </div>
            <div class="space-y-3 min-w-36">
              <For
                each=move || rows.get()
                key=|row| row.label.clone()
                children=move |row| {
                  let current_value = metric_value(rows, row.label.clone());
                  let label_id = row.label.clone();
                  let label = move || translated_label(&label_id, &i18n);
                  let (dot, _, _) = status_style(&row.label);
                  let percent = move || {
                    let sum = total();
                    if sum == 0 { 0 } else { current_value.get() * 100 / sum }
                  };
                  view! {
                    <div class="flex gap-4 justify-between items-center text-xs">
                      <span class="flex gap-2 items-center text-secondary">
                        <span class=format!("size-2.5 rounded-full {dot}")></span>
                        {label}
                      </span>
                      <span class="ml-1 font-bold tabular-nums text-ink text-muted">
                        {move || { DisplayFormat::new(&i18n.locale()).percent(percent() as f64 / 100.0) }}
                      </span>
                    </div>
                  }
                }
              />
            </div>
          </div>
        </Show>

        <Show when=move || kind == "bars" && !rows.with(|items| items.is_empty())>
          <div class="space-y-5">
            <For
              each=move || rows.get()
              key=|row| row.label.clone()
              children=move |row| {
                let current_value = metric_value(rows, row.label.clone());
                let label_id = row.label.clone();
                let label = move || translated_label(&label_id, &i18n);
                let width = move || ratio(current_value.get(), maximum());
                let (_, bar, _) = status_style(&row.label);
                view! {
                  <div>
                    <div class="flex gap-3 justify-between items-center mb-1.5 text-xs">
                      <span class="font-medium truncate text-secondary">{label}</span>
                      <span class="font-bold tabular-nums shrink-0 text-ink">
                        {move || { DisplayFormat::new(&i18n.locale()).integer(current_value.get()) }}
                      </span>
                    </div>
                    <div class="overflow-hidden h-3 rounded-full bg-surface-muted">
                      <div
                        class=format!(
                          "h-full rounded-full bg-gradient-to-r {bar} transition-[width] duration-700 ease-out",
                        )
                        style=move || format!("width: {}%", width())
                      ></div>
                    </div>
                  </div>
                }
              }
            />
          </div>
        </Show>

        <Show when=move || kind == "tiles" && !rows.with(|items| items.is_empty())>
          <div class="grid grid-cols-2 gap-3">
            <For
              each=move || rows.get()
              key=|row| row.label.clone()
              children=move |row| {
                let (dot, _, _) = status_style(&row.label);
                let key = row.label.clone();
                let current_value = Memo::new(move |_| {
                  rows.with(|items| { items.iter().find(|item| item.label == key).map_or(0, |item| item.value) })
                });
                let label_id = row.label.clone();
                let label = move || translated_label(&label_id, &i18n);
                let share = move || {
                  let sum = total();
                  if sum == 0 { 0 } else { current_value.get() * 100 / sum }
                };
                view! {
                  <div class=concat!(
                    "p-4 rounded-xl border transition duration-200 hover:border-amber-300 border-line ",
                    "bg-surface-muted/40 hover:scale-[1.02]",
                  )>
                    <div class="flex gap-2 justify-between items-center mb-3">
                      <span class="text-xs font-semibold text-secondary">{label}</span>
                      <span class=format!("size-2.5 rounded-full {dot}")></span>
                    </div>
                    <p class="m-0 text-3xl font-extrabold tabular-nums text-ink">
                      {move || { DisplayFormat::new(&i18n.locale()).integer(current_value.get()) }}
                    </p>
                    <p class="mt-1 mb-0 text-xs text-muted">
                      {move || { DisplayFormat::new(&i18n.locale()).percent(share() as f64 / 100.0) }}
                    </p>
                  </div>
                }
              }
            />
          </div>
        </Show>

        <Show when=move || kind == "columns" && !rows.with(|items| items.is_empty())>
          <div class=concat!(
            "flex overflow-x-auto relative gap-2 items-end px-3 pt-4 h-52 bg-gradient-to-b to-transparent rounded-xl ",
            "from-emerald-50/60 dark:from-emerald-950/20",
          )>
            <div class="absolute inset-x-3 top-1/4 border-t border-dashed pointer-events-none border-line"></div>
            <div class="absolute inset-x-3 top-2/4 border-t border-dashed pointer-events-none border-line"></div>
            <div class="absolute inset-x-3 top-3/4 border-t border-dashed pointer-events-none border-line"></div>
            <For
              each=move || rows.get()
              key=|row| row.label.clone()
              children=move |row| {
                let key = row.label.clone();
                let current_value = Memo::new(move |_| {
                  rows.with(|items| { items.iter().find(|item| item.label == key).map_or(0, |item| item.value) })
                });
                let height = move || {
                  ratio(current_value.get(), maximum()).max(if current_value.get() > 0 { 5.0 } else { 0.0 })
                };
                let value = move || { DisplayFormat::new(&i18n.locale()).integer(current_value.get()) };
                let label = row.label.clone();
                let tooltip_label = label.clone();
                let tooltip = move || format!("{}: {}", tooltip_label, value());
                view! {
                  <div class="flex z-10 flex-col flex-1 gap-1 justify-end items-center h-full min-w-12" title=tooltip>
                    <span class="font-bold tabular-nums text-[10px] text-secondary">{value}</span>
                    <div
                      class=format!(
                        "w-full max-w-10 rounded-t-lg bg-gradient-to-t {color} to-emerald-300 \
                        shadow-sm transition-[height] duration-700 ease-out",
                      )
                      style=move || format!("height: {}%", height())
                    ></div>
                    <span class="w-full text-center truncate text-[10px] text-muted">{label}</span>
                  </div>
                }
              }
            />
          </div>
        </Show>
      </article>
    }
}

fn ratio(value: i64, maximum: i64) -> f64 {
    if maximum <= 0 {
        0.0
    } else {
        (value as f64 / maximum as f64 * 100.0).max(if value > 0 {
            2.0
        } else {
            0.0
        })
    }
}

fn metric_value(rows: ReadSignal<Vec<ChartRow>>, label: String) -> Memo<i64> {
    Memo::new(move |_| {
        rows.with(|items| {
            items
                .iter()
                .find(|item| item.label == label)
                .map_or(0, |item| item.value)
        })
    })
}

fn donut_gradient(rows: &[ChartRow]) -> String {
    let total = rows.iter().map(|row| row.value.max(0)).sum::<i64>();
    if total == 0 {
        return "conic-gradient(#e2e8f0 0% 100%)".to_owned();
    }
    let mut cursor = 0.0;
    let stops = rows
        .iter()
        .map(|row| {
            let start = cursor;
            cursor += row.value.max(0) as f64 / total as f64 * 100.0;
            let (_, _, color) = status_style(&row.label);
            format!("{color} {start}% {cursor}%")
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("conic-gradient({stops})")
}

fn translated_label(label: &str, i18n: &I18n) -> String {
    let key = match label {
        "draft" => Some("ui-draft"),
        "confirmed" => Some("ui-confirmed"),
        "cancelled" => Some("ui-cancelled"),
        "active" => Some("ui-active"),
        "inactive" => Some("ui-inactive"),
        _ => None,
    };
    key.map(|key| i18n.text(key))
        .unwrap_or_else(|| label.to_owned())
}

fn status_style(status: &str) -> (&'static str, &'static str, &'static str) {
    match status {
        "draft" | "inactive" => {
            ("bg-amber-500", "from-amber-400 to-orange-500", "#f59e0b")
        }
        "confirmed" | "active" => {
            ("bg-emerald-500", "from-emerald-400 to-teal-500", "#10b981")
        }
        "cancelled" => ("bg-rose-500", "from-rose-400 to-pink-500", "#f43f5e"),
        _ => ("bg-blue-500", "from-blue-400 to-indigo-500", "#3b82f6"),
    }
}
