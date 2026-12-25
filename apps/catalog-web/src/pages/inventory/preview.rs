//! Selected product and warehouse stock, independent of the paginated ledger.

use super::data::BalancePage;
use crate::{api, formatting::DisplayFormat, forms::positive_id, i18n::I18n};
use leptos::{prelude::*, task::spawn_local};
use serde_json::Value;

#[derive(Clone)]
struct Stock {
    product: Value,
    quantity: i64,
}

#[component]
pub(super) fn stock_preview(
    warehouse_id: ReadSignal<String>,
    product_id: ReadSignal<String>,
    delta: RwSignal<String>,
    revision: ReadSignal<u64>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let stock = RwSignal::new(None::<Stock>);
    let loading = RwSignal::new(false);
    let error = RwSignal::new(String::new());
    let retry = RwSignal::new(0u64);
    let scope = StoredValue::new(crate::request_scope::RequestScope::new());
    Effect::new(move |_| {
        revision.track();
        retry.track();
        let warehouse = warehouse_id.get();
        let product = product_id.get();
        let ticket = scope.get_value().begin();
        stock.set(None);
        error.set(String::new());
        loading.set(false);
        if !positive_id(&warehouse) || !positive_id(&product) {
            return;
        }
        loading.set(true);
        spawn_local(async move {
            let result = load_stock(&warehouse, &product, &ticket).await;
            if !ticket.is_current() {
                return;
            }
            match result {
                Ok(value) => stock.set(Some(value)),
                Err(message) => error.set(message),
            }
            loading.set(false);
        });
    });
    let current =
        move || stock.with(|stock| stock.as_ref().map(|stock| stock.quantity));
    let change = move || {
        let value = delta.get();
        if value.trim().is_empty() {
            Some(0)
        } else {
            value.parse::<i64>().ok()
        }
    };
    let projected = move || current()?.checked_add(change()?);
    let invalid = move || projected().is_some_and(|quantity| quantity < 0);
    let formatted = move |quantity: Option<i64>| {
        quantity
            .map(|quantity| {
                DisplayFormat::new(&i18n.locale()).integer(quantity)
            })
            .unwrap_or_else(|| "—".to_owned())
    };

    view! {
      <section
        class="col-span-full p-4 min-w-0 rounded-xl border border-line bg-surface"
        data-testid="inventory-stock-preview"
        aria-label=move || i18n.text("ui-inventory-preview")
      >
        <Show when=move || loading.get()>
          <p class="m-0 text-sm text-muted" role="status">
            {move || i18n.text("ui-loading")}
          </p>
        </Show>
        <Show when=move || !error.get().is_empty()>
          <p class="m-0 text-sm text-error" role="alert">
            {move || i18n.error_text(&error.get())}
            <button type="button" class="ml-2 underline" on:click=move |_| retry.update(|value| *value += 1)>
              {move || i18n.text("ui-retry")}
            </button>
          </p>
        </Show>
        <Show when=move || !loading.get() && error.get().is_empty() && stock.with(Option::is_none)>
          <p class="m-0 text-sm text-muted">{move || i18n.text("ui-inventory-preview-select")}</p>
        </Show>
        <Show when=move || stock.with(Option::is_some)>
          <div class="flex flex-wrap gap-2 justify-between items-baseline mb-3 min-w-0">
            <strong class="text-sm break-words text-ink" data-testid="inventory-preview-product">
              {move || {
                stock
                  .with(|stock| {
                    stock.as_ref().and_then(|stock| stock.product["name"].as_str()).unwrap_or_default().to_owned()
                  })
              }}
            </strong>
            <span class="font-mono text-xs break-all text-muted">
              {move || {
                stock
                  .with(|stock| {
                    stock.as_ref().and_then(|stock| stock.product["sku"].as_str()).unwrap_or_default().to_owned()
                  })
              }}
            </span>
          </div>
          <dl class="grid grid-cols-1 gap-3 m-0 sm:grid-cols-3" aria-live="polite" aria-atomic="true">
            <div class="p-3 rounded-lg bg-surface-muted">
              <dt class="text-xs text-muted">{move || i18n.text("ui-inventory-current-stock")}</dt>
              <dd class="m-0 mt-1 text-xl font-bold tabular-nums text-ink" data-testid="inventory-preview-current">
                {move || formatted(current())}
              </dd>
            </div>
            <div class="p-3 rounded-lg bg-surface-muted">
              <dt class="text-xs text-muted">{move || i18n.text("ui-inventory-change")}</dt>
              <dd class="m-0 mt-1 text-xl font-bold tabular-nums text-secondary" data-testid="inventory-preview-change">
                {move || {
                  let value = formatted(change());
                  if change().is_some_and(|quantity| quantity > 0) { format!("+{value}") } else { value }
                }}
              </dd>
            </div>
            <div
              class="p-3 rounded-lg border"
              class:border-error=invalid
              class:bg-error-bg=invalid
              class:border-line=move || !invalid()
              class:bg-success-bg=move || !invalid()
            >
              <dt class="text-xs text-secondary">{move || i18n.text("ui-inventory-projected-stock")}</dt>
              <dd
                class="m-0 mt-1 text-xl font-bold tabular-nums"
                class:text-error=invalid
                class:text-success-text=move || !invalid()
                data-testid="inventory-preview-projected"
              >
                {move || formatted(projected())}
              </dd>
            </div>
          </dl>
          <Show when=invalid>
            <p class="mt-3 mb-0 text-xs font-semibold text-error" role="alert">
              {move || i18n.text("ui-inventory-preview-insufficient")}
            </p>
          </Show>
        </Show>
      </section>
    }
}

async fn load_stock(
    warehouse: &str,
    product: &str,
    ticket: &crate::request_scope::Ticket,
) -> Result<Stock, String> {
    let details =
        api::get_for_scope::<Value>(&format!("/products/{product}"), ticket)
            .await?;
    if !ticket.is_current() {
        return Err(String::new());
    }
    let balances = api::get_for_scope::<BalancePage>(
        &format!("/warehouses/{warehouse}/inventory?product_id={product}&page=1&per_page=1"),
        ticket,
    )
    .await?;
    Ok(Stock { product: details, quantity: balances.total_quantity })
}
