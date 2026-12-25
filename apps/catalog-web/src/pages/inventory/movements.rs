//! Read-only warehouse movement ledger with readable event and quantity styling.

use crate::formatting::DisplayFormat;
use crate::i18n::I18n;
use leptos::prelude::*;
use serde_json::Value;

#[component]
pub(crate) fn panel(data: ReadSignal<Vec<Value>>) -> impl IntoView {
    let i18n = expect_context::<I18n>();

    view! {
      <section class="overflow-hidden min-w-0 rounded-2xl border shadow-sm border-line bg-surface">
        <header class="flex flex-wrap gap-3 justify-between items-center py-4 px-5 border-b border-line">
          <div>
            <h2 class="m-0 text-base font-bold text-ink">{move || i18n.text("ui-inventory-movements")}</h2>
            <p class="mt-1 mb-0 text-xs text-muted">{move || i18n.text("ui-inventory-ledger-description")}</p>
          </div>
          <span class=concat!(
            "py-1 px-3 text-xs font-bold tabular-nums rounded-full border border-line bg-surface-muted ",
            "text-secondary",
          )>{move || { DisplayFormat::new(&i18n.locale()).integer(data.with(|rows| rows.len()) as i64) }}</span>
        </header>
        <Show when=move || data.with(|rows| rows.is_empty())>
          <p class="py-10 px-5 m-0 text-sm text-center text-muted">
            {move || i18n.text("ui-inventory-movements-empty")}
          </p>
        </Show>
        <Show when=move || data.with(|rows| !rows.is_empty())>
          <div class="overflow-auto max-h-[420px]">
            <table class="w-full text-left border-collapse min-w-[720px]">
              <thead class=concat!(
                "sticky top-0 font-extrabold uppercase ",
                "bg-table-header text-[10px] tracking-[.08em] text-muted",
              )>
                <tr>
                  <th class="py-3 px-5">{move || i18n.text("ui-movement-type")}</th>
                  <th class="py-3 px-5">{move || i18n.text("ui-products")}</th>
                  <th class="py-3 px-5">{move || i18n.text("ui-order")}</th>
                  <th class="py-3 px-5 text-right">{move || i18n.text("ui-inventory-change")}</th>
                  <th class="py-3 px-5">{move || i18n.text("ui-created")}</th>
                </tr>
              </thead>
              <tbody>
                <For
                  each=move || data.get()
                  key=|row| row["id"].as_i64().unwrap_or_default()
                  children=move |row| {
                    let movement_type = row["kind"].as_str().unwrap_or("—");
                    let (label, badge) = match movement_type {
                      "adjustment" => ("ui-movement-adjustment", "bg-accent-soft text-accent"),
                      "order_confirm" => ("ui-movement-order-confirm", "bg-error-bg text-error"),
                      "order_cancel" => ("ui-movement-order-cancel", "bg-success-bg text-success-text"),
                      _ => ("ui-movement-type", "bg-surface-muted text-secondary"),
                    };
                    let product_id = row["product_id"].as_i64().unwrap_or_default();
                    let order_id = row["order_id"]
                      .as_i64()
                      .map(|id| format!("#{id}"))
                      .unwrap_or_else(|| "—".to_owned());
                    let delta = row["delta"].as_i64().unwrap_or_default();
                    let delta_label = move || {
                      format!(
                        "{}{value}",
                        if delta > 0 { "+" } else { "" },
                        value = DisplayFormat::new(&i18n.locale()).integer(delta),
                      )
                    };
                    let delta_style = if delta > 0 { "text-success-text" } else { "text-error" };
                    let created_at = row["created_at"].as_str().unwrap_or("—").to_owned();
                    view! {
                      <tr class="border-t transition-colors border-line-soft hover:bg-surface-muted">
                        <td class="py-3 px-5">
                          <span class=format!(
                            "inline-flex rounded-full px-2.5 py-1 text-[11px] font-bold {badge}",
                          )>{move || i18n.text(label)}</span>
                        </td>
                        <td class="py-3 px-5 text-sm font-semibold text-ink">{format!("#{product_id}")}</td>
                        <td class="py-3 px-5 text-sm text-secondary">{order_id}</td>
                        <td class=format!(
                          "px-5 py-3 text-right text-sm font-extrabold tabular-nums {delta_style}",
                        )>{delta_label}</td>
                        <td class="py-3 px-5 text-xs tabular-nums text-muted">
                          {move || { DisplayFormat::new(&i18n.locale()).datetime(&created_at) }}
                        </td>
                      </tr>
                    }
                  }
                />
              </tbody>
            </table>
          </div>
        </Show>
      </section>
    }
}
