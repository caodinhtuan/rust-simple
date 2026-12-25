//! Read-only warehouse inventory balances presented as a compact responsive table.

use crate::formatting::DisplayFormat;
use crate::i18n::I18n;
use leptos::prelude::*;
use serde_json::Value;

#[component]
pub(crate) fn panel(
    data: ReadSignal<Vec<Value>>,
    total: ReadSignal<i64>,
    total_quantity: ReadSignal<i64>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let indexed_rows = Memo::new(move |_| {
        data.with(|rows| {
            crate::row_index::build(rows, |row| row["product_id"].as_i64())
        })
    });

    view! {
      <section class="overflow-hidden min-w-0 rounded-2xl border shadow-sm border-line bg-surface">
        <header class="flex flex-wrap gap-3 justify-between items-center py-4 px-5 border-b border-line">
          <div>
            <h2 class="m-0 text-base font-bold text-ink">{move || i18n.text("ui-inventory-balances")}</h2>
            <p class="mt-1 mb-0 text-xs text-muted">
              {move || {
                i18n
                  .text_with_args(
                    "ui-inventory-item-count",
                    &[("count", DisplayFormat::new(&i18n.locale()).integer(total.get()))],
                  )
              }}
            </p>
          </div>
          <div class="py-2 px-3 text-right rounded-xl bg-success-bg">
            <span class="block font-bold tracking-wide uppercase text-[10px] text-success-text">
              {move || i18n.text("ui-inventory-total-units")}
            </span>
            <span class="text-lg font-extrabold tabular-nums text-success-text">
              {move || DisplayFormat::new(&i18n.locale()).integer(total_quantity.get())}
            </span>
          </div>
        </header>
        <Show when=move || data.with(|rows| rows.is_empty())>
          <p class="py-10 px-5 m-0 text-sm text-center text-muted">
            {move || i18n.text("ui-inventory-balances-empty")}
          </p>
        </Show>
        <Show when=move || data.with(|rows| !rows.is_empty())>
          <div class="overflow-auto max-h-[420px]">
            <table class="w-full text-left border-collapse min-w-[520px]">
              <thead class=concat!(
                "sticky top-0 font-extrabold uppercase ",
                "bg-table-header text-[10px] tracking-[.08em] text-muted",
              )>
                <tr>
                  <th class="py-3 px-5">{move || i18n.text("ui-products")}</th>
                  <th class="py-3 px-5 text-right">{move || i18n.text("ui-quantity")}</th>
                  <th class="py-3 px-5">{move || i18n.text("ui-updated")}</th>
                </tr>
              </thead>
              <tbody>
                <For
                  each=move || data.get()
                  key=|row| row["product_id"].as_i64().unwrap_or_default()
                  children=move |row| {
                    let product_id = row["product_id"].as_i64().unwrap_or_default();
                    let current = Memo::new(move |_| {
                      indexed_rows
                        .with(|index| {
                          data
                            .with(|rows| {
                              index
                                .get(&product_id)
                                .and_then(|position| rows.get(*position))
                                .cloned()
                                .unwrap_or_default()
                            })
                        })
                    });
                    // The keyed row survives refreshes with the same product ID.
                    // Read its current data instead of capturing the initial values.
                    view! {
                      <tr class="border-t transition-colors border-line-soft hover:bg-surface-muted">
                        <td class="py-3 px-5 text-sm font-semibold text-ink">{format!("#{product_id}")}</td>
                        <td class="py-3 px-5 text-right">
                          <span class=concat!(
                            "inline-flex justify-center py-1 px-2.5 text-sm font-extrabold tabular-nums rounded-lg ",
                            "min-w-16 bg-success-bg text-success-text",
                          )>
                            {move || {
                              current
                                .with(|row| { DisplayFormat::new(&i18n.locale()).cell("quantity", &row["quantity"]) })
                            }}
                          </span>
                        </td>
                        <td class="py-3 px-5 text-xs tabular-nums text-muted">
                          {move || {
                            current
                              .with(|row| { DisplayFormat::new(&i18n.locale()).cell("updated_at", &row["updated_at"]) })
                          }}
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
