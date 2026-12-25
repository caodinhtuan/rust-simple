//! Inventory page composition for balances, movements, and stock adjustments.

use crate::api;
use crate::components::focus_first_invalid::FocusFirstInvalid;
use crate::components::form_controls::ReferenceSelectInput;
use crate::components::pagination::Pagination;
use crate::forms::positive_id;
use crate::i18n::I18n;
use data::InventoryPages;
use leptos::prelude::*;
use leptos::task::spawn_local;
use lucide_leptos::RefreshCw;
use serde_json::Value;

pub(crate) mod adjustment;
pub(crate) mod balances;
mod data;
pub(crate) mod movements;
mod preview;

#[component]
pub(crate) fn page() -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let warehouse_id = RwSignal::new(String::new());
    let product_id = RwSignal::new(String::new());
    let delta = RwSignal::new(String::new());
    let idempotency_key = RwSignal::new(new_inventory_idempotency_key());
    let snapshot_loaded = RwSignal::new(false);
    let stock_revision = RwSignal::new(0u64);
    let balances = RwSignal::new(Vec::<Value>::new());
    let movements = RwSignal::new(Vec::<Value>::new());
    let balance_page = RwSignal::new(1u32);
    let balance_size = RwSignal::new(20u32);
    let balance_total = RwSignal::new(0i64);
    let total_quantity = RwSignal::new(0i64);
    let movement_page = RwSignal::new(1u32);
    let movement_size = RwSignal::new(20u32);
    let movement_total = RwSignal::new(0i64);
    let current_pages = move || InventoryPages {
        balance_page: balance_page.get(),
        balance_size: balance_size.get(),
        movement_page: movement_page.get(),
        movement_size: movement_size.get(),
    };
    let commit_snapshot =
        move |balance: data::BalancePage,
              movement: crate::models::Page<Value>| {
            balance_page.set(balance.pagination.page);
            balance_size.set(balance.pagination.per_page);
            balance_total.set(balance.pagination.total);
            total_quantity.set(balance.total_quantity);
            movement_page.set(movement.pagination.page);
            movement_size.set(movement.pagination.per_page);
            movement_total.set(movement.pagination.total);
            balances.set(balance.data);
            movements.set(movement.data);
            snapshot_loaded.set(true);
            stock_revision.update(|revision| *revision += 1);
        };
    let message = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let read_error = RwSignal::new(false);
    let field_errors =
        RwSignal::new(std::collections::HashMap::<String, String>::new());
    let focus_invalid_request = RwSignal::new(0_u64);

    let scope = StoredValue::new(crate::request_scope::RequestScope::new());
    Effect::new(move |_| {
        warehouse_id.track();
        scope.get_value().begin();
        snapshot_loaded.set(false);
        balance_page.set(1);
        movement_page.set(1);
        balance_total.set(0);
        movement_total.set(0);
        total_quantity.set(0);
        read_error.set(false);
        balances.set(vec![]);
        movements.set(vec![]);
        message.set(String::new());
        busy.set(false);
    });
    let load_inventory = move |pages: InventoryPages| {
        let warehouse = warehouse_id.get();
        if !positive_id(&warehouse) {
            read_error.set(true);
            message.set(i18n.text("ui-enter-valid-warehouse-id"));
            return;
        }
        let ticket = scope.get_value().begin();
        read_error.set(false);
        message.set(String::new());
        busy.set(true);
        spawn_local(async move {
            let result =
                data::load_inventory_snapshot(&warehouse, pages, &ticket).await;
            if !ticket.is_current() {
                return;
            }
            match result {
                Ok((balance_data, movement_data)) => {
                    commit_snapshot(balance_data, movement_data);
                    message.set(String::new());
                }
                Err(error) => {
                    read_error.set(true);
                    message.set(error);
                }
            }
            busy.set(false);
        });
    };

    let adjust = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        let warehouse = warehouse_id.get();
        let product = product_id.get().parse::<i64>();
        let delta_value = delta.get().parse::<i64>();
        let key = idempotency_key.get();
        let mut errors = std::collections::HashMap::new();
        if !positive_id(&warehouse) {
            errors.insert(
                "warehouse_id".to_owned(),
                required_field_error(i18n, "ui-warehouses"),
            );
        }
        if product.as_ref().map_or(true, |value| *value <= 0) {
            errors.insert(
                "product_id".to_owned(),
                required_field_error(i18n, "ui-products"),
            );
        }
        if delta_value.as_ref().map_or(true, |value| *value == 0) {
            errors
                .insert("delta".to_owned(), i18n.text("ui-adjustment-invalid"));
        }
        if key.trim().is_empty() {
            errors.insert(
                "idempotency_key".to_owned(),
                required_field_error(i18n, "ui-idempotency-key"),
            );
        }
        field_errors.set(errors.clone());
        if !errors.is_empty() {
            focus_invalid_request
                .update(|request| *request = request.wrapping_add(1));
            return;
        }
        let (Ok(product_id), Ok(delta_amount)) = (product, delta_value) else {
            return;
        };
        let ticket = scope.get_value().begin();
        read_error.set(false);
        message.set(String::new());
        busy.set(true);
        let pages = current_pages();
        spawn_local(async move {
            let path = format!("/warehouses/{warehouse}/inventory-adjustments");
            let body = serde_json::json!({"product_id": product_id, "delta": delta_amount, "idempotency_key": key});
            let result = api::post_validated::<_, Value>(&path, &body).await;
            if !ticket.is_current() {
                return;
            }
            match result {
                Ok(_) => {
                    let snapshot = data::load_inventory_snapshot(
                        &warehouse, pages, &ticket,
                    )
                    .await;
                    if !ticket.is_current() {
                        return;
                    }
                    match snapshot {
                        Ok((balance_data, movement_data)) => {
                            commit_snapshot(balance_data, movement_data);
                            message.set(i18n.text("ui-adjustment-saved"));
                            delta.set(String::new());
                            idempotency_key
                                .set(new_inventory_idempotency_key());
                        }
                        Err(error) => {
                            stock_revision.update(|revision| *revision += 1);
                            read_error.set(true);
                            message.set(error);
                        }
                    }
                }
                Err(error) => {
                    stock_revision.update(|revision| *revision += 1);
                    let has_fields = !error.fields.is_empty();
                    if has_fields {
                        focus_invalid_request.update(|request| {
                            *request = request.wrapping_add(1)
                        });
                    }
                    field_errors.set(error.fields.into_iter().collect());
                    if !has_fields {
                        message.set(error.message);
                    }
                }
            }
            busy.set(false);
        });
    };

    view! {
      <section
        id="inventory-form-area"
        class=concat!(
          "overflow-y-auto p-5 mx-auto h-full min-h-0 rounded-2xl border border-line bg-surface ",
          "shadow-[0_12px_35px_#0000000a] max-[760px]:p-3",
        )
      >
        <FocusFirstInvalid container_id="inventory-form-area" request=focus_invalid_request.read_only() />
        <p class="mb-1.5 font-extrabold text-blue-500 uppercase text-[11px] tracking-[.14em]">
          {move || i18n.text("ui-stock-ledger")}
        </p>
        <h1 class="mb-4 font-bold tracking-tight text-[26px] text-ink">{move || i18n.text("ui-inventory")}</h1>
        <div class="grid grid-cols-2 gap-4 max-[760px]:grid-cols-1">
          <ReferenceSelectInput
            disabled=Signal::derive(move || busy.get())
            label="ui-warehouses"
            path=Signal::derive(|| "/warehouses?page=1&per_page=100".to_owned())
            value=warehouse_id
            display_field="name"
            secondary_field="code"
            placeholder="ui-select-record"
            error=Signal::derive(move || { field_errors.get().get("warehouse_id").cloned().unwrap_or_default() })
          />
          <ReferenceSelectInput
            disabled=Signal::derive(move || busy.get())
            label="ui-products"
            path=Signal::derive(|| "/products?page=1&per_page=100".to_owned())
            value=product_id
            display_field="name"
            secondary_field="sku"
            placeholder="ui-select-record"
            error=Signal::derive(move || { field_errors.get().get("product_id").cloned().unwrap_or_default() })
          />
          <button
            class=concat!(
              "inline-flex gap-2 items-center py-2 px-3 text-sm font-semibold text-white rounded-lg border ",
              "disabled:cursor-wait border-catalog-500 bg-catalog-500 hover:bg-catalog-600 disabled:opacity-55",
            )
            on:click=move |_| load_inventory(current_pages())
            disabled=busy
          >
            <RefreshCw size=16 />
            {move || i18n.text("ui-load-balances-movements")}
          </button>
        </div>
        <adjustment::Form
          warehouse_id=warehouse_id.read_only()
          product_id=product_id.read_only()
          revision=stock_revision.read_only()
          delta
          idempotency_key
          field_errors
          busy=busy.read_only()
          on_submit=Callback::new(adjust)
        />
        <Show when=move || busy.get()>
          <div class="flex gap-2 items-center mt-4 text-sm text-muted" role="status" aria-live="polite">
            <span
              class="rounded-full border-2 animate-spin size-4 border-accent/25 border-t-accent"
              aria-hidden="true"
            ></span>
            <span>{move || i18n.text("ui-loading")}</span>
          </div>
        </Show>
        <Show when=move || !message.get().is_empty()>
          <p
            class=concat!(
              "overflow-auto p-3 mt-4 max-w-full text-sm whitespace-pre-wrap rounded-lg border border-line ",
              "bg-surface-muted text-secondary [overflow-wrap:anywhere]",
            )
            role=move || if read_error.get() { "alert" } else { "status" }
          >
            {move || i18n.error_text(&message.get())}
            <Show when=move || read_error.get() && positive_id(&warehouse_id.get())>
              <button
                type="button"
                class="ml-2 underline"
                disabled=busy
                on:click=move |_| load_inventory(current_pages())
              >
                {move || i18n.text("ui-retry")}
              </button>
            </Show>
          </p>
        </Show>
        <Show when=move || !snapshot_loaded.get() && !busy.get() && !read_error.get()>
          <p class="mt-6 text-sm text-muted" role="status">
            {move || i18n.text("ui-inventory-load-first")}
          </p>
        </Show>
        <Show when=move || snapshot_loaded.get()>
          <div class="grid gap-5 mt-6 xl:grid-cols-2">
            <div class="min-w-0" data-inventory="balances">
              <balances::Panel
                data=balances.read_only()
                total=balance_total.read_only()
                total_quantity=total_quantity.read_only()
              />
              <Pagination
                page=balance_page.read_only()
                page_size=balance_size.read_only()
                total=balance_total.read_only()
                visible_count=Signal::derive(move || balances.with(Vec::len))
                busy=busy.read_only()
                on_page=Callback::new(move |page| load_inventory(InventoryPages {
                  balance_page: page,
                  ..current_pages()
                }))
                on_page_size=Callback::new(move |size| load_inventory(InventoryPages {
                  balance_page: 1,
                  balance_size: size,
                  ..current_pages()
                }))
              />
            </div>
            <div class="min-w-0" data-inventory="movements">
              <movements::Panel data=movements.read_only() />
              <Pagination
                page=movement_page.read_only()
                page_size=movement_size.read_only()
                total=movement_total.read_only()
                visible_count=Signal::derive(move || movements.with(Vec::len))
                busy=busy.read_only()
                on_page=Callback::new(move |page| load_inventory(InventoryPages {
                  movement_page: page,
                  ..current_pages()
                }))
                on_page_size=Callback::new(move |size| load_inventory(InventoryPages {
                  movement_page: 1,
                  movement_size: size,
                  ..current_pages()
                }))
              />
            </div>
          </div>
        </Show>
      </section>
    }
}

fn required_field_error(i18n: I18n, label_key: &str) -> String {
    i18n.text_with_args("ui-field-required", &[("field", i18n.text(label_key))])
}

fn new_inventory_idempotency_key() -> String {
    web_sys::window()
        .and_then(|window| window.crypto().ok())
        .map(|crypto| format!("inventory-{}", crypto.random_uuid()))
        .unwrap_or_default()
}
