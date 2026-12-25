//! Order detail with draft line editing and dedicated lifecycle actions.

use crate::api;
use crate::components::{
    back_button::BackButton, confirm_dialog::ConfirmDialog,
};
use crate::formatting::DisplayFormat;
use crate::forms::positive_id;
use crate::i18n::I18n;
use crate::pages::orders::lifecycle::transition_order;
use crate::pages::orders::status_presentation;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::{use_navigate, use_params_map};
use lucide_leptos::{
    Ban, Check, ChevronDown, FileText, Pencil, RotateCw, Save, Undo2,
};
use serde_json::Value;

#[component]
pub(crate) fn page() -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let params = use_params_map();
    let invoice_id = RwSignal::new(None);
    let navigate = use_navigate();
    let back_to_list = {
        let navigate = navigate.clone();
        Callback::new(move |_| navigate("/orders", Default::default()))
    };
    let order = RwSignal::new(None::<Value>);
    let item_stock =
        RwSignal::new(std::collections::BTreeMap::<i64, (i64, i64)>::new());
    let information_surface = Signal::derive(move || {
        let current = order.get();
        let Some(current) = current else {
            return "border-line bg-surface";
        };
        match current["status"].as_str() {
            Some("cancelled") => {
                return "border-order-cancelled-border bg-order-cancelled-bg/50";
            }
            Some("confirmed") => {
                return "border-order-confirmed-border bg-order-confirmed-bg/50";
            }
            Some("draft") => {}
            _ => return "border-line bg-surface",
        }
        let stock = item_stock.get();
        let item_count = current["items"].as_array().map_or(0, Vec::len);
        let status = if stock.is_empty() || stock.len() != item_count {
            "unknown"
        } else if stock
            .values()
            .any(|(quantity, available)| available < quantity)
        {
            "insufficient"
        } else if stock.values().any(|(quantity, available)| {
            *available < quantity.saturating_mul(2)
        }) {
            "low"
        } else {
            "sufficient"
        };
        match status {
            "insufficient" => {
                "border-stock-danger-border bg-stock-danger-bg/50"
            }
            "low" => "border-stock-warning-border bg-stock-warning-bg/50",
            "sufficient" => {
                "border-stock-success-border bg-stock-success-bg/50"
            }
            _ => "border-line bg-surface",
        }
    });
    let on_stock_change = Callback::new(
        move |(product_id, quantity, available): (i64, i64, Option<i64>)| {
            item_stock.update(|stock| {
                if let Some(available) = available {
                    stock.insert(product_id, (quantity, available));
                } else {
                    stock.remove(&product_id);
                }
            });
        },
    );
    let order_status = Signal::derive(move || {
        order
            .get()
            .as_ref()
            .and_then(|value| value["status"].as_str())
            .unwrap_or_default()
            .to_owned()
    });
    let customer_name = RwSignal::new(String::new());
    let warehouse_name = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let editing = RwSignal::new(false);
    let editing_item_count = RwSignal::new(0_u32);
    let order_items_dirty = RwSignal::new(false);
    let order_items_save_request = RwSignal::new(0_u64);
    let dialog_open = RwSignal::new(false);
    let pending_action = RwSignal::new(None::<&'static str>);
    let dialog_error = RwSignal::new(String::new());
    // Transitions belong to the page, not to the dialog owner that closes on submit.
    let lifecycle_scope =
        StoredValue::new(crate::request_scope::RequestScope::new());

    let scope = StoredValue::new(crate::request_scope::RequestScope::new());
    let error = RwSignal::new(String::new());
    let reload = RwSignal::new(0u64);
    Effect::new(move |_| {
        reload.track();
        item_stock.set(Default::default());
        editing.set(false);
        editing_item_count.set(0);
        order_items_dirty.set(false);
        let ticket = scope.get_value().begin();
        error.set(String::new());
        customer_name.set(String::new());
        warehouse_name.set(String::new());
        let id = params.get().get("id").unwrap_or_default();
        if !positive_id(&id) {
            order.set(None);
            busy.set(false);
            error.set(i18n.text("ui-select-valid-id"));
            return;
        }
        order.set(None);
        busy.set(true);
        spawn_local(async move {
            let result =
                api::get_for_scope::<Value>(&format!("/orders/{id}"), &ticket)
                    .await;
            if !ticket.is_current() {
                return;
            }
            match result {
                Ok(value) => {
                    let customer_id = value["customer_id"].as_i64();
                    let warehouse_id = value["warehouse_id"].as_i64();
                    if let Some(customer_id) = customer_id {
                        let customer = api::get_for_scope::<Value>(
                            &format!("/customers/{customer_id}"),
                            &ticket,
                        )
                        .await;
                        if !ticket.is_current() {
                            return;
                        }
                        match customer {
                            Ok(customer) => customer_name.set(
                                customer["full_name"]
                                    .as_str()
                                    .unwrap_or_default()
                                    .to_owned(),
                            ),
                            Err(message) => error.set(message),
                        }
                    }
                    if let Some(warehouse_id) = warehouse_id {
                        let warehouse = api::get_for_scope::<Value>(
                            &format!("/warehouses/{warehouse_id}"),
                            &ticket,
                        )
                        .await;
                        if !ticket.is_current() {
                            return;
                        }
                        match warehouse {
                            Ok(warehouse) => warehouse_name.set(
                                warehouse["name"]
                                    .as_str()
                                    .unwrap_or_default()
                                    .to_owned(),
                            ),
                            Err(message) => error.set(message),
                        }
                    }
                    if !ticket.is_current() {
                        return;
                    }
                    order.set(Some(value));
                }
                Err(message) => error.set(message),
            }
            if ticket.is_current() {
                busy.set(false);
            }
        });
    });

    let request_lifecycle = move |action: &'static str| {
        pending_action.set(Some(action));
        dialog_error.set(String::new());
        dialog_open.set(true);
    };

    let confirm_lifecycle = Callback::new(move |_| {
        let id = params.get().get("id").unwrap_or_default();
        if let Some(action) = pending_action.get().filter(|_| positive_id(&id))
        {
            dialog_open.set(false);
            transition_order(
                id,
                action,
                order,
                busy,
                error,
                lifecycle_scope.get_value(),
            );
        }
    });
    let cancel_dialog = Callback::new(move |_| {
        dialog_open.set(false);
        pending_action.set(None);
    });

    view! {
      <section class=concat!(
        "flex overflow-hidden flex-col p-4 mx-auto h-full min-h-0 max-h-full rounded-2xl border shadow-sm ",
        "border-line bg-surface max-[760px]:p-3",
      )>
        <div class="flex flex-wrap gap-3 justify-between items-center mb-2">
          <div class="flex flex-wrap gap-3 items-center">
            <BackButton on_click=back_to_list />
            <h1 class="m-0 text-2xl font-bold text-ink">
              {move || {
                order
                  .get()
                  .as_ref()
                  .and_then(|value| value["id"].as_i64())
                  .map(|id| i18n.text_with_args("ui-order-number", &[("id", id.to_string())]))
                  .unwrap_or_else(|| i18n.text("ui-orders"))
              }}
            </h1>
            <Show when=move || !order_status.get().is_empty()>
              <span class=move || {
                format!(
                  "inline-flex items-center gap-1.5 text-sm font-semibold {}",
                  status_presentation(&order_status.get()).2,
                )
              }>
                <svg
                  xmlns="http://www.w3.org/2000/svg"
                  width="20"
                  height="20"
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.5"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                  class=move || {
                    format!(
                      "lucide lucide-monitor-activity preview-icon shrink-0 {}",
                      status_presentation(&order_status.get()).2,
                    )
                  }
                >
                  <path d="M12 17v4" />
                  <path d=concat!(
                    "M18 10h-2.315a1 1 0 00-.932.64l-.787 2.034a.5.5 0 01-.932 0l-2.068-5.348a.5.5 0 00-.932 0l-.787 ",
                    "2.035a1 1 0 01-.932.639H6",
                  ) />
                  <path d="M8 21h8" />
                  <rect x="2" y="3" width="20" height="14" rx="2" />
                </svg>
                {move || i18n.text(status_presentation(&order_status.get()).0)}
              </span>
            </Show>
          </div>
          <div class="flex flex-wrap gap-3 items-center">
            <super::invoice::InvoiceDialog selected=invoice_id />
          </div>
          <Show when=move || !order_status.get().is_empty()>
            <div class="flex flex-wrap gap-2 justify-end items-center">
              <Show when=move || order.with(Option::is_some)>
                <button
                  type="button"
                  class=crate::components::button_styles::BUTTON_SECONDARY
                  aria-haspopup="dialog"
                  on:click=move |_| {
                    invoice_id.set(order.with(|order| order.as_ref().and_then(|row| row["id"].as_i64())))
                  }
                >
                  <span class="inline-flex shrink-0" aria-hidden="true">
                    <FileText size=16 />
                  </span>
                  {move || i18n.text("ui-invoice-view")}
                </button>
              </Show>
              <Show when=move || order_status.get() == "draft">
                <button
                  type="button"
                  class=crate::components::button_styles::BUTTON_SECONDARY
                  disabled=move || busy.get()
                  on:click=move |_| {
                    order_items_dirty.set(false);
                    editing.update(|value| *value = !*value);
                  }
                >
                  {move || {
                    if editing.get() {
                      view! { <Undo2 size=16 /> }.into_any()
                    } else {
                      view! { <Pencil size=16 /> }.into_any()
                    }
                  }}
                  {move || i18n.text(if editing.get() { "ui-order-discard-edit" } else { "ui-order-edit" })}
                </button>
              </Show>
              <Show when=move || editing.get() && order_items_dirty.get()>
                <button
                  type="button"
                  class=crate::components::button_styles::BUTTON_PRIMARY
                  disabled=move || busy.get()
                  on:click=move |_| order_items_save_request.update(|request| *request = request.wrapping_add(1))
                >
                  <Save size=16 />
                  {move || i18n.text("ui-order-save-all")}
                </button>
              </Show>
              <Show when=move || order_status.get() == "draft">
                <button
                  type="button"
                  class=concat!(
                    "inline-flex gap-2 items-center py-2.5 px-4 text-sm font-bold text-white bg-emerald-600 ",
                    "rounded-lg border ",
                    "border-emerald-600 shadow-sm transition cursor-pointer hover:bg-emerald-700 hover:shadow-md ",
                    "hover:-translate-y-0.5 disabled:opacity-50 disabled:cursor-wait",
                  )
                  disabled=move || busy.get() || editing.get()
                  on:click=move |_| request_lifecycle("confirm")
                >
                  <Check size=16 />
                  {move || i18n.text("ui-confirm-order")}
                </button>
              </Show>
              <Show when=move || matches!(order_status.get().as_str(), "draft" | "confirmed")>
                <button
                  type="button"
                  class=concat!(
                    "inline-flex gap-2 items-center py-2.5 px-4 text-sm font-bold rounded-lg border transition ",
                    "cursor-pointer ",
                    "disabled:opacity-50 disabled:cursor-wait border-stock-danger-border bg-surface text-error ",
                    "hover:bg-error-bg focus-visible:outline-2 focus-visible:outline-offset-2 ",
                    "focus-visible:outline-error",
                  )
                  disabled=move || busy.get() || editing.get()
                  on:click=move |_| request_lifecycle("cancel")
                >
                  <Ban size=16 />
                  {move || i18n.text("ui-cancel-order")}
                </button>
              </Show>
            </div>
          </Show>
        </div>
        <Show when=move || !order_status.get().is_empty()>
          <p class="mb-3 text-xs text-muted">
            {move || {
              i18n
                .text(
                  match order_status.get().as_str() {
                    "draft" => "ui-order-status-draft-help",
                    "confirmed" => "ui-order-status-confirmed-help",
                    "cancelled" => "ui-order-status-cancelled-help",
                    _ => "ui-order-status-unknown-help",
                  },
                )
            }}
          </p>
        </Show>
        <Show when=move || !error.get().is_empty()>
          <p role="alert" class="p-3 mb-2 text-sm text-error bg-error-bg">
            {move || i18n.error_text(&error.get())}
            <button
              type="button"
              class="inline-flex gap-1 items-center ml-2 underline"
              on:click=move |_| reload.update(|v| *v += 1)
            >
              <RotateCw size=14 />
              {move || i18n.text("ui-retry")}
            </button>
          </p>
        </Show>
        <Show when=move || busy.get()>
          <p role="status" class="text-sm text-muted">
            {move || i18n.text("ui-loading")}
          </p>
        </Show>
        {move || {
          order
            .get()
            .map(|value| {
              let status = value["status"].as_str().unwrap_or_default().to_owned();
              let is_draft = status == "draft";
              let item_order_status = StoredValue::new(status.clone());
              let order_data = value.clone();
              let warehouse_id = order_data["warehouse_id"].as_i64().unwrap_or_default();
              let editable_order = StoredValue::new(value.clone());
              let items = StoredValue::new(value["items"].as_array().cloned().unwrap_or_default());
              let order_id = value["id"].as_i64().unwrap_or_default();
              view! {
                <div class="flex flex-col flex-1 min-h-0">
                  <details open class=move || format!("group mb-5 rounded-xl border {}", information_surface.get())>
                    <summary class=concat!(
                      "flex justify-between items-center py-3 px-4 text-sm font-semibold list-none cursor-pointer ",
                      "outline-none focus-visible:ring-2 text-ink group-open:border-b group-open:border-line ",
                      "focus-visible:ring-accent",
                    )>
                      <span>{move || i18n.text("ui-order-information")}</span>
                      <span class="transition-transform shrink-0 text-muted group-open:rotate-180" aria-hidden="true">
                        <ChevronDown size=16 />
                      </span>
                    </summary>
                    <dl class="grid gap-3 p-4 mb-5 rounded-xl sm:grid-cols-2">
                      <div>
                        <dt class="text-xs font-semibold text-muted">{move || i18n.text("ui-customer")}</dt>
                        <dd class="m-0 font-semibold text-ink">{move || customer_name.get()}</dd>
                      </div>
                      <div>
                        <dt class="text-xs font-semibold text-muted">{move || i18n.text("ui-warehouses")}</dt>
                        <dd class="m-0 font-semibold text-ink">{move || warehouse_name.get()}</dd>
                      </div>
                      <div>
                        <dt class="text-xs font-semibold text-muted">{move || i18n.text("ui-delivery-address")}</dt>
                        <dd class="m-0 font-semibold text-ink">
                          {order_data["address_line"].as_str().unwrap_or("—").to_owned()}
                        </dd>
                      </div>
                      <div>
                        <dt class="text-xs font-semibold text-muted">{move || i18n.text("ui-order-total")}</dt>
                        <dd class="m-0 font-semibold text-ink">
                          {move || { DisplayFormat::new(&i18n.locale()).cell("total_vnd", &order_data["total_vnd"]) }}
                        </dd>
                      </div>
                    </dl>
                  </details>
                  <h2 class="mb-3 text-base font-bold shrink-0 text-ink">{move || i18n.text("ui-order-item")}</h2>
                  <Show when=move || is_draft && editing.get()>
                    <div class=concat!(
                      "overflow-auto overscroll-contain flex-1 p-3 ",
                      "min-w-0 min-h-0 rounded-xl border border-line",
                    )>
                      <super::editor::OrderEditor
                        initial_order=editable_order.get_value()
                        order
                        order_id
                        customer_name=customer_name.get()
                        warehouse_name=warehouse_name.get()
                        dirty_state=order_items_dirty
                        save_request=order_items_save_request
                        on_close=Callback::new(move |_| {
                          editing.set(false);
                          order_items_dirty.set(false);
                        })
                        on_saved=Callback::new(move |_| { reload.update(|value| *value += 1) })
                      />
                    </div>
                  </Show>
                  <Show when=move || !editing.get()>
                    <div class="overflow-auto overscroll-contain flex-1 min-w-0 min-h-0 rounded-xl border border-line">
                      <table data-testid="order-items-table" class="w-full text-sm text-left border-collapse min-w-170">
                        <thead class="sticky top-0 z-10 text-xs bg-surface-muted text-muted">
                          <tr>
                            <th scope="col" class="py-3 px-4 font-semibold">
                              {move || i18n.text("ui-products")}
                            </th>
                            <th scope="col" class="py-3 px-4 w-32 font-semibold text-right">
                              {move || i18n.text("ui-quantity")}
                            </th>
                            <th scope="col" class="py-3 px-4 w-36 font-semibold text-right">
                              {move || i18n.text("ui-stock-available")}
                            </th>
                            <th scope="col" class="py-3 px-4 font-semibold text-right">
                              {move || i18n.text("ui-order-unit-price")}
                            </th>
                            <th scope="col" class="py-3 px-4 font-semibold text-right">
                              {move || i18n.text("ui-order-subtotal")}
                            </th>
                            <Show when=move || { editing_item_count.get() > 0 }>
                              <th scope="col" class="py-3 px-3 font-semibold text-right">
                                {move || i18n.text("ui-order-line-actions")}
                              </th>
                            </Show>
                          </tr>
                        </thead>
                        <tbody>
                          <For
                            each=move || { items.get_value().into_iter().enumerate().collect::<Vec<_>>() }
                            key=|(_, item)| item["product_id"].as_i64().unwrap_or_default()
                            children=move |(index, item)| {
                              let product_id = item["product_id"].as_i64().unwrap_or_default();
                              let quantity = item["quantity"].as_i64().unwrap_or(1);
                              view! {
                                <super::item_quantity::OrderItemRow
                                  order_id
                                  product_id
                                  warehouse_id
                                  quantity
                                  first=index == 0
                                  busy
                                  editing_item_count
                                  on_stock_change
                                  unit_price=item["unit_price_vnd"].as_i64().unwrap_or_default()
                                  name=item["name_snapshot"].as_str().unwrap_or("—").to_owned()
                                  sku=item["sku_snapshot"].as_str().unwrap_or("—").to_owned()
                                  editable=is_draft
                                  order_status=item_order_status.get_value()
                                />
                              }
                            }
                          />
                        </tbody>
                      </table>
                    </div>
                  </Show>
                </div>
              }
            })
        }}
      </section>
      <ConfirmDialog
        open=dialog_open.read_only()
        busy=busy.read_only()
        title=Signal::derive(move || match pending_action.get() {
          Some("confirm") => i18n.text("ui-order-confirm-title"),
          Some("cancel") => i18n.text("ui-order-cancel-title"),
          _ => String::new(),
        })
        message=Signal::derive(move || match pending_action.get() {
          Some("confirm") => i18n.text("ui-order-confirm-message"),
          Some("cancel") => i18n.text("ui-order-cancel-message"),
          _ => String::new(),
        })
        confirm_label=Signal::derive(move || match pending_action.get() {
          Some("confirm") => i18n.text("ui-confirm"),
          Some("cancel") => i18n.text("ui-order-cancel-action"),
          _ => i18n.text("ui-confirm"),
        })
        destructive=Signal::derive(move || pending_action.get() == Some("cancel"))
        error=dialog_error.into()
        on_cancel=cancel_dialog
        on_confirm=confirm_lifecycle
      />
    }
}
