//! Change one existing draft line without replacing other clients' line edits.
use crate::{
    api,
    formatting::DisplayFormat,
    forms::{format_integer, normalize_integer_input},
    i18n::I18n,
};
use leptos::{prelude::*, task::spawn_local};
use lucide_leptos::{Pencil, Save, X};
use serde_json::Value;

#[component]
pub(super) fn order_item_row(
    order_id: i64,
    product_id: i64,
    warehouse_id: i64,
    quantity: i64,
    first: bool,
    unit_price: i64,
    name: String,
    sku: String,
    editable: bool,
    order_status: String,
    busy: RwSignal<bool>,
    editing_item_count: RwSignal<u32>,
    on_stock_change: Callback<(i64, i64, Option<i64>)>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let confirmed = order_status == "confirmed";
    let cancelled = order_status == "cancelled";
    let input = RwSignal::new(quantity.to_string());
    let input_focused = RwSignal::new(false);
    let saved_quantity = RwSignal::new(quantity);
    let editing = RwSignal::new(false);
    let saving_row = RwSignal::new(false);
    let input_node = NodeRef::<leptos::html::Input>::new();
    let error = RwSignal::new(String::new());
    let product_status = RwSignal::new(None::<String>);
    let available_quantity = RwSignal::new(None::<i64>);
    Effect::new(move |_| {
        on_stock_change.run((
            product_id,
            saved_quantity.get(),
            available_quantity.get(),
        ));
    });
    let scope = StoredValue::new(crate::request_scope::RequestScope::new());
    let status_scope =
        StoredValue::new(crate::request_scope::RequestScope::new());
    Effect::new(move |_| {
        let ticket = status_scope.get_value().begin();
        spawn_local(async move {
            let inventory_path = format!(
                "/warehouses/{warehouse_id}/inventory?product_id={product_id}&per_page=1"
            );
            let product_path = format!("/products/{product_id}");
            let (result, product_result) = futures_util::join!(
                api::get_for_scope::<Value>(&inventory_path, &ticket),
                api::get_for_scope::<Value>(&product_path, &ticket),
            );
            if let (true, Ok(page)) = (ticket.is_current(), result) {
                available_quantity.set(Some(
                    page["data"][0]["quantity"].as_i64().unwrap_or(0),
                ));
            }
            if let (true, Ok(product)) = (ticket.is_current(), product_result) {
                product_status
                    .set(product["status"].as_str().map(str::to_owned));
            }
        });
    });
    let form_id = StoredValue::new(format!(
        "order-{order_id}-product-{product_id}-quantity"
    ));
    Effect::new(move |_| {
        if !editing.get() {
            return;
        }
        if let Some(node) = input_node.get() {
            let _ = node.focus();
            node.select();
        }
    });
    let start_edit = move || {
        if editable
            && !busy.get_untracked()
            && !saving_row.get_untracked()
            && !editing.get_untracked()
        {
            error.set(String::new());
            editing.set(true);
            editing_item_count.update(|count| *count = count.saturating_add(1));
        }
    };
    let cancel_edit = move || {
        if !busy.get_untracked() && !saving_row.get_untracked() {
            input.set(saved_quantity.get_untracked().to_string());
            error.set(String::new());
            if editing.get_untracked() {
                editing.set(false);
                editing_item_count
                    .update(|count| *count = count.saturating_sub(1));
            }
        }
    };
    let subtotal = move || {
        input
            .get()
            .parse::<i64>()
            .ok()
            .filter(|quantity| (1..=10_000).contains(quantity))
            .and_then(|quantity| unit_price.checked_mul(quantity))
            .map(|total| DisplayFormat::new(&i18n.locale()).vnd(total))
            .unwrap_or_else(|| "—".to_owned())
    };
    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        if !editable
            || !editing.get_untracked()
            || busy.get_untracked()
            || saving_row.get_untracked()
        {
            return;
        }
        let quantity = input
            .get_untracked()
            .parse::<i64>()
            .ok()
            .filter(|q| (1..=10_000).contains(q));
        let Some(quantity) = quantity else {
            error.set(i18n.text("ui-order-quantity-range"));
            if let Some(input) = input_node.get() {
                let _ = input.focus();
            }
            return;
        };
        error.set(String::new());
        saving_row.set(true);
        let ticket = scope.get_value().begin();
        spawn_local(async move {
            let result = api::patch_validated::<_, Value>(
                &format!("/orders/{order_id}/items/{product_id}"),
                &serde_json::json!({"quantity":quantity}),
            )
            .await;
            if !ticket.is_current() {
                return;
            }
            saving_row.set(false);
            match result {
                Ok(_) => {
                    saved_quantity.set(quantity);
                    input.set(quantity.to_string());
                    if editing.get_untracked() {
                        editing.set(false);
                        editing_item_count
                            .update(|count| *count = count.saturating_sub(1));
                    }
                }
                Err(failure) => {
                    error.set(
                        failure
                            .fields
                            .get("quantity")
                            .cloned()
                            .unwrap_or(failure.message),
                    );
                    if let Some(input) = input_node.get() {
                        let _ = input.focus();
                    }
                }
            }
        });
    };
    let stock_text_class = move || {
        if !editable {
            return if confirmed {
                "text-order-confirmed-text"
            } else if cancelled {
                "text-order-cancelled-text"
            } else {
                "text-ink"
            };
        }
        let requested = input
            .get()
            .parse::<i64>()
            .unwrap_or_else(|_| saved_quantity.get());
        match available_quantity.get() {
            Some(0) => "text-stock-danger-text",
            Some(available) if available < requested => {
                "text-stock-warning-text"
            }
            Some(_) => "text-stock-success-text",
            None => "text-ink",
        }
    };
    view! {
      <tr
        data-testid="order-item-row"
        class=move || {
          let requested = input.get().parse::<i64>().unwrap_or_else(|_| saved_quantity.get());
          let divider = if first { "" } else { "border-t border-line " };
          let state = if !editable {
            if confirmed {
              "bg-order-confirmed-bg/50 [&>td:first-child]:shadow-[inset_4px_0_0_var(--order-confirmed-text)]"
            } else if cancelled {
              "bg-order-cancelled-bg/50 [&>td:first-child]:shadow-[inset_4px_0_0_var(--order-cancelled-text)]"
            } else {
              "bg-surface"
            }
          } else {
            match available_quantity.get() {
              Some(0) => "bg-stock-danger-bg/50 [&>td:first-child]:shadow-[inset_4px_0_0_var(--stock-danger-text)]",
              Some(available) if available < requested => {
                "bg-stock-warning-bg/50 [&>td:first-child]:shadow-[inset_4px_0_0_var(--stock-warning-text)]"
              }
              Some(_) => "bg-stock-success-bg/50 [&>td:first-child]:shadow-[inset_4px_0_0_var(--stock-success-text)]",
              None => "bg-surface",
            }
          };
          format!("{divider}align-top {state}")
        }
      >
        <td class="py-3 px-4">
          <p class=move || format!("m-0 font-semibold {}", stock_text_class())>{name}</p>
          <p class="flex flex-wrap gap-y-1 gap-x-2 items-center mt-1 mb-0 text-xs text-muted">
            <span class="font-mono">{sku}</span>
            <Show when=move || product_status.get().is_some()>
              <span class=move || {
                let style = match product_status.get().as_deref() {
                  Some("active") => "border-stock-success-border bg-stock-success-bg text-stock-success-text",
                  Some("inactive") => "border-stock-danger-border bg-stock-danger-bg text-stock-danger-text",
                  _ => "border-line bg-surface-muted text-secondary",
                };
                format!(
                  "inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 \
                text-[11px] font-semibold {style}",
                )
              }>
                <span class="bg-current rounded-full size-1.5 shrink-0" aria-hidden="true"></span>
                {move || {
                  product_status
                    .get()
                    .map(|status| i18n.text(crate::pages::crud::helpers::status_label_key(&status)))
                    .unwrap_or_default()
                }}
              </span>
            </Show>
          </p>
        </td>
        <td class="py-3 px-4 tabular-nums text-right">
          <Show when=move || editable fallback=move || DisplayFormat::new(&i18n.locale()).integer(saved_quantity.get())>
            <Show when=move || !editing.get()>
              <button
                type="button"
                data-testid="order-item-quantity-display"
                class=concat!(
                  "inline-flex gap-2 items-center py-1 px-2 font-semibold rounded cursor-pointer disabled:opacity-50 ",
                  "group text-ink hover:bg-surface-muted focus-visible:outline-2 focus-visible:outline-accent",
                )
                title=move || i18n.text("ui-order-edit-quantity-help")
                disabled=busy
                on:click=move |_| start_edit()
                on:keydown=move |event: web_sys::KeyboardEvent| {
                  if matches!(event.key().as_str(), "Enter" | "F2" | " ") {
                    event.prevent_default();
                    start_edit();
                  }
                }
              >
                <span class=concat!(
                  "opacity-100 transition-opacity sm:opacity-0 sm:group-hover:opacity-100 ",
                  "sm:group-focus-visible:opacity-100",
                )>
                  <Pencil size=13 />
                </span>
                {move || DisplayFormat::new(&i18n.locale()).integer(saved_quantity.get())}
              </button>
            </Show>
            <Show when=move || editing.get()>
              <form
                id=form_id.get_value()
                data-testid="order-item-quantity"
                novalidate
                on:submit=submit
                on:keydown=move |event: web_sys::KeyboardEvent| {
                  if event.key() == "Escape" {
                    event.prevent_default();
                    cancel_edit();
                  }
                }
              >
                <input
                  node_ref=input_node
                  type="text"
                  inputmode="numeric"
                  required
                  disabled=busy
                  class="px-2 w-24 h-9 text-right rounded-lg border border-input-border bg-input text-ink"
                  aria-label=move || i18n.text("ui-quantity")
                  prop:value=move || {
                    let value = input.get();
                    if input_focused.get() { value } else { format_integer(&value) }
                  }
                  aria-invalid=move || (!error.get().is_empty()).to_string()
                  on:focus=move |_| input_focused.set(true)
                  on:blur=move |_| input_focused.set(false)
                  on:input=move |event| input.set(normalize_integer_input(&event_target_value(&event)))
                />
                <Show when=move || !error.get().is_empty()>
                  <small role="alert" class="block mt-1 text-xs max-w-40 text-error">
                    {move || i18n.error_text(&error.get())}
                  </small>
                </Show>
              </form>
            </Show>
          </Show>
        </td>
        <td class="py-3 px-4 font-semibold tabular-nums text-right">
          <div class="flex flex-col gap-1 items-end">
            <span class=move || {
              if !editable {
                return "text-secondary";
              }
              let requested = input.get().parse::<i64>().unwrap_or_else(|_| saved_quantity.get());
              match available_quantity.get() {
                Some(0) => "text-stock-danger-text",
                Some(available) if available < requested => "text-stock-warning-text",
                Some(_) => "text-stock-success-text",
                None => "text-secondary",
              }
            }>
              {move || {
                available_quantity
                  .get()
                  .map(|quantity| DisplayFormat::new(&i18n.locale()).integer(quantity))
                  .unwrap_or_else(|| "—".to_owned())
              }}
            </span>
            <Show when=move || editable && available_quantity.get().is_some()>
              <span class=move || {
                let requested = input.get().parse::<i64>().unwrap_or_else(|_| saved_quantity.get());
                match available_quantity.get() {
                  Some(0) => {
                    "rounded-full border border-stock-danger-border bg-surface px-2 py-0.5 \
                    text-[10px] font-semibold text-stock-danger-text"
                  }
                  Some(available) if available < requested => {
                    "rounded-full border border-stock-warning-border bg-surface px-2 py-0.5 \
                    text-[10px] font-semibold text-stock-warning-text"
                  }
                  Some(_) => {
                    "rounded-full border border-stock-success-border bg-surface px-2 py-0.5 \
                    text-[10px] font-semibold text-stock-success-text"
                  }
                  None => "hidden",
                }
              }>
                {move || {
                  let requested = input.get().parse::<i64>().unwrap_or_else(|_| saved_quantity.get());
                  match available_quantity.get() {
                    Some(0) => i18n.text("ui-stock-out-of-stock"),
                    Some(available) if available < requested => i18n.text("ui-stock-insufficient"),
                    Some(_) => i18n.text("ui-stock-sufficient"),
                    None => String::new(),
                  }
                }}
              </span>
            </Show>
          </div>
        </td>
        <td class="py-3 px-4 tabular-nums text-right whitespace-nowrap text-secondary">
          {move || DisplayFormat::new(&i18n.locale()).vnd(unit_price)}
        </td>
        <td
          data-testid="order-item-subtotal"
          class="py-3 px-4 font-semibold tabular-nums text-right whitespace-nowrap text-ink"
          aria-live="polite"
        >
          {subtotal}
        </td>
        <Show when=move || { editing_item_count.get() > 0 }>
          <td class="py-3 px-3 text-right whitespace-nowrap">
            <div class="flex flex-nowrap gap-2 justify-end items-center min-h-10 min-w-40">
              <Show when=move || editable && editing.get()>
                <button
                  type="button"
                  class=concat!(
                    "inline-flex gap-1.5 justify-center items-center py-2 px-2.5 text-xs font-semibold ",
                    "whitespace-nowrap ",
                    "rounded-lg border transition disabled:opacity-50 shrink-0 border-line bg-surface text-secondary ",
                    "hover:bg-surface-muted",
                  )
                  disabled=move || busy.get() || saving_row.get()
                  on:click=move |_| cancel_edit()
                >
                  <X size=14 />
                  {move || i18n.text("ui-cancel")}
                </button>
                <button
                  type="submit"
                  form=form_id.get_value()
                  class=concat!(
                    "inline-flex gap-1.5 justify-center items-center py-2 px-2.5 text-xs font-semibold text-white ",
                    "whitespace-nowrap rounded-lg border transition disabled:opacity-50 shrink-0 border-catalog-500 ",
                    "bg-catalog-500 hover:bg-catalog-600",
                  )
                  disabled=move || busy.get() || saving_row.get() || input.get() == saved_quantity.get().to_string()
                >
                  <Save size=14 />
                  {move || i18n.text("ui-save-changes")}
                </button>
              </Show>
            </div>
          </td>
        </Show>
      </tr>
    }
}
