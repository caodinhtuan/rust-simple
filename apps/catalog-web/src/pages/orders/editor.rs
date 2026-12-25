//! Draft line editor; all additions, replacements and removals save atomically.
use crate::components::{
    button_styles::{BUTTON_DANGER, BUTTON_PRIMARY, BUTTON_SECONDARY},
    focus_first_invalid::FocusFirstInvalid,
    form_controls::{ReferenceSelectInput, TextInput},
};
use crate::forms::{format_integer, normalize_integer_input};
use crate::{api, i18n::I18n};
use leptos::{prelude::*, task::spawn_local};
use lucide_leptos::{ChevronDown, Plus, Save, Trash, Undo2, X};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy)]
struct Row {
    key: u64,
    product: RwSignal<String>,
    quantity: RwSignal<String>,
}

#[component]
pub(super) fn order_editor(
    initial_order: Value,
    order: RwSignal<Option<Value>>,
    order_id: i64,
    customer_name: String,
    warehouse_name: String,
    dirty_state: RwSignal<bool>,
    save_request: RwSignal<u64>,
    on_close: Callback<()>,
    on_saved: Callback<()>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let original_customer =
        initial_order["customer_id"].as_i64().unwrap_or_default();
    let address = RwSignal::new(String::new());
    let recipient_name = RwSignal::new(String::new());
    let phone = RwSignal::new(String::new());
    let address_line = RwSignal::new(String::new());
    let city = RwSignal::new(String::new());
    let address_errors = RwSignal::new(BTreeMap::<String, String>::new());
    let address_focus_request = RwSignal::new(0_u64);
    let new_address = RwSignal::new(false);
    let has_saved_address = RwSignal::new(None::<bool>);
    let saving_address = RwSignal::new(false);
    let saved_address = StoredValue::new(
        initial_order["address_line"]
            .as_str()
            .unwrap_or("—")
            .to_owned(),
    );
    let initial = initial_order["items"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let initial_items = initial
        .iter()
        .map(|item| {
            (
                item["product_id"].as_i64().unwrap_or_default().to_string(),
                item["quantity"].as_i64().unwrap_or(1).to_string(),
            )
        })
        .collect::<Vec<_>>();
    let next_key = StoredValue::new(initial.len() as u64);
    let rows = RwSignal::new(
        initial
            .into_iter()
            .enumerate()
            .map(|(key, item)| Row {
                key: key as u64,
                product: RwSignal::new(
                    item["product_id"].as_i64().unwrap_or_default().to_string(),
                ),
                quantity: RwSignal::new(
                    item["quantity"].as_i64().unwrap_or(1).to_string(),
                ),
            })
            .collect::<Vec<_>>(),
    );
    let dirty = Signal::derive(move || {
        let current = rows.get();
        !address.get().is_empty()
            || current.len() != initial_items.len()
            || current.iter().zip(initial_items.iter()).any(
                |(row, (product, quantity))| {
                    row.product.get() != *product
                        || row.quantity.get() != *quantity
                },
            )
    });
    Effect::new(move |_| dirty_state.set(dirty.get()));
    let pending_scroll_row = RwSignal::new(None::<u64>);
    Effect::new(move |_| {
        if let Some(key) = pending_scroll_row.get() {
            if let Some(row) = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| {
                    document.get_element_by_id(&format!("order-edit-row-{key}"))
                })
            {
                row.scroll_into_view_with_bool(false);
            }
            pending_scroll_row.set(None);
        }
    });
    let saving = RwSignal::new(false);
    let fab_open = RwSignal::new(false);
    let fab_hovered = RwSignal::new(false);
    let fab_hover_epoch = RwSignal::new(0_u64);
    let errors = RwSignal::new(BTreeMap::<String, String>::new());
    let focus_invalid_request = RwSignal::new(0_u64);
    let message = RwSignal::new(String::new());
    let scope = StoredValue::new(crate::request_scope::RequestScope::new());
    let address_scope =
        StoredValue::new(crate::request_scope::RequestScope::new());
    let address_ticket = address_scope.get_value().begin();
    spawn_local(async move {
        let result = api::get_for_scope::<Value>(
            &format!("/customers/{original_customer}/addresses?per_page=1"),
            &address_ticket,
        )
        .await;
        match result {
            Ok(page) => {
                let exists = page["data"]
                    .as_array()
                    .is_some_and(|items| !items.is_empty());
                has_saved_address.set(Some(exists));
                if !exists {
                    new_address.set(true);
                }
            }
            Err(error) => {
                has_saved_address.set(Some(false));
                new_address.set(true);
                message.set(error);
            }
        }
    });
    let save_new_address = move |_| {
        if saving_address.get_untracked() {
            return;
        }
        let mut fields = BTreeMap::new();
        for (name, value, label) in [
            (
                "recipient_name",
                recipient_name.get(),
                "field-recipient-name",
            ),
            ("phone", phone.get(), "field-phone"),
            ("address_line", address_line.get(), "field-address-line"),
            ("city", city.get(), "field-city"),
        ] {
            if value.trim().is_empty() {
                fields.insert(
                    name.to_owned(),
                    i18n.text_with_args(
                        "ui-field-required",
                        &[("field", i18n.text(label))],
                    ),
                );
            }
        }
        address_errors.set(fields.clone());
        if !fields.is_empty() {
            address_focus_request
                .update(|request| *request = request.wrapping_add(1));
            return;
        }
        saving_address.set(true);
        message.set(String::new());
        spawn_local(async move {
            let result = api::post_validated::<_, Value>(
                &format!("/customers/{original_customer}/addresses"),
                &serde_json::json!({
                    "recipient_name": recipient_name.get_untracked(),
                    "phone": phone.get_untracked(),
                    "address_line": address_line.get_untracked(),
                    "city": city.get_untracked()
                }),
            )
            .await;
            saving_address.set(false);
            match result {
                Ok(value) => {
                    address.set(
                        value["id"].as_i64().unwrap_or_default().to_string(),
                    );
                    new_address.set(false);
                }
                Err(error) => {
                    let has_field_errors = !error.fields.is_empty();
                    address_errors.set(error.fields);
                    if has_field_errors {
                        address_focus_request.update(|request| {
                            *request = request.wrapping_add(1)
                        });
                    } else {
                        message.set(error.message);
                    }
                }
            }
        });
    };
    let add_product = move || {
        let key = next_key.get_value();
        next_key.set_value(key + 1);
        rows.update(|rows| {
            rows.push(Row {
                key,
                product: RwSignal::new(String::new()),
                quantity: RwSignal::new("1".into()),
            })
        });
        pending_scroll_row.set(Some(key));
        errors.set(BTreeMap::new());
        message.set(String::new());
    };
    let save_all = Callback::new(move |()| {
        if saving.get_untracked() {
            return;
        }
        let current = rows.get_untracked();
        let mut fields = BTreeMap::new();
        let mut products = HashSet::new();
        let mut items = Vec::new();
        let customer_id = Some(original_customer);
        let warehouse_id = initial_order["warehouse_id"].as_i64();
        let address_id = address
            .get_untracked()
            .parse::<i64>()
            .ok()
            .filter(|id| *id > 0);
        if has_saved_address.get_untracked() == Some(false)
            && address_id.is_none()
        {
            fields.insert(
                "address_id".to_owned(),
                i18n.text("ui-select-address"),
            );
        }
        for (key, value) in
            [("customer_id", customer_id), ("warehouse_id", warehouse_id)]
        {
            if value.is_none() {
                fields.insert(key.to_owned(), i18n.text("ui-select-valid-id"));
            }
        }
        if current.is_empty() || current.len() > 100 {
            message.set(i18n.text("ui-order-items-count"));
            return;
        }
        message.set(String::new());
        for (index, row) in current.iter().enumerate() {
            let product = row
                .product
                .get_untracked()
                .parse::<i64>()
                .ok()
                .filter(|id| *id > 0);
            let quantity = row
                .quantity
                .get_untracked()
                .parse::<i64>()
                .ok()
                .filter(|q| (1..=10_000).contains(q));
            if product.is_none() {
                fields.insert(
                    format!("items.{index}.product_id"),
                    i18n.text("ui-select-valid-id"),
                );
            }
            if quantity.is_none() {
                fields.insert(
                    format!("items.{index}.quantity"),
                    i18n.text("ui-order-quantity-range"),
                );
            }
            if let Some(product) = product {
                if !products.insert(product) {
                    fields.insert(
                        format!("items.{index}.product_id"),
                        i18n.text("ui-order-duplicate-product"),
                    );
                }
                if let Some(quantity) = quantity {
                    items.push(serde_json::json!({"product_id":product,"quantity":quantity}));
                }
            }
        }
        let invalid = !fields.is_empty();
        errors.set(fields);
        if invalid {
            focus_invalid_request
                .update(|request| *request = request.wrapping_add(1));
            return;
        }
        let ticket = scope.get_value().begin();
        saving.set(true);
        spawn_local(async move {
            let result = api::put_validated::<_, Value>(
                &format!("/orders/{order_id}"),
                &serde_json::json!({
                    "customer_id": customer_id,
                    "warehouse_id": warehouse_id,
                    "address_id": address_id,
                    "items": items,
                }),
            )
            .await;
            if !ticket.is_current() {
                return;
            }
            saving.set(false);
            match result {
                Ok(value) => {
                    on_close.run(());
                    order.set(Some(value));
                    on_saved.run(());
                }
                Err(error) => {
                    message.set(error.message);
                    if !error.fields.is_empty() {
                        focus_invalid_request.update(|request| {
                            *request = request.wrapping_add(1)
                        });
                    }
                    errors.set(error.fields);
                }
            }
        });
    });
    let save_request_seen = StoredValue::new(save_request.get_untracked());
    let requested_save_all = save_all;
    Effect::new(move |_| {
        let request = save_request.get();
        if request != save_request_seen.get_value() {
            save_request_seen.set_value(request);
            if dirty.get_untracked() {
                requested_save_all.run(());
                fab_open.set(false);
            }
        }
    });
    let submit_save_all = save_all;
    let submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        submit_save_all.run(());
    };
    view! {
      <form id="order-items-editor-form" data-testid="order-items-editor" class="space-y-3" novalidate on:submit=submit>
        <FocusFirstInvalid container_id="order-items-editor-form" request=focus_invalid_request.read_only() />
        <p class="text-sm text-muted">{move || i18n.text("ui-order-edit-help")}</p>
        <details class="rounded-xl border group border-line bg-surface-muted">
          <summary class=concat!(
            "flex justify-between items-center py-3 px-4 text-sm font-semibold list-none rounded-xl cursor-pointer ",
            "outline-none focus-visible:ring-2 text-ink group-open:border-b group-open:border-line ",
            "focus-visible:ring-accent",
          )>
            <span>{move || i18n.text("ui-customer")}</span>
            <span class="transition-transform shrink-0 text-muted group-open:rotate-180" aria-hidden="true">
              <ChevronDown size=16 />
            </span>
          </summary>
          <div class="grid gap-3 p-3 sm:grid-cols-2">
            <label>
              {move || i18n.text("ui-customer")}
              <p class="py-2.5 px-3 m-0 rounded-lg border border-line bg-surface text-ink">{customer_name.clone()}</p>
            </label>
            <label>
              {move || i18n.text("ui-warehouses")}
              <p class="py-2.5 px-3 m-0 rounded-lg border border-line bg-surface text-ink">{warehouse_name.clone()}</p>
            </label>
            <div class="sm:col-span-2">
              <ReferenceSelectInput
                label="ui-delivery-address"
                value=address
                required=false
                path=Signal::derive(move || { format!("/customers/{original_customer}/addresses") })
                display_field="address_line"
                secondary_field="city"
                placeholder="ui-select-address"
                empty_label=Signal::derive(move || { i18n.text("ui-order-keep-address") })
                disabled=Signal::derive(move || saving.get())
                error=Signal::derive(move || { errors.get().get("address_id").cloned().unwrap_or_default() })
              />
              <button
                type="button"
                class="inline-flex gap-1 items-center mt-2 text-sm font-semibold underline text-accent"
                disabled=saving
                on:click=move |_| {
                  recipient_name.set(String::new());
                  phone.set(String::new());
                  address_line.set(String::new());
                  city.set(String::new());
                  address_errors.set(BTreeMap::new());
                  message.set(String::new());
                  new_address.set(true);
                }
              >
                <Plus size=14 />
                {move || i18n.text("ui-order-add-address")}
              </button>
              <Show when=move || new_address.get()>
                <div class="grid fixed inset-0 z-50 place-items-center p-4 bg-black/50" role="presentation">
                  <section
                    id="new-order-address-form"
                    class="p-5 w-full max-w-xl rounded-2xl border shadow-2xl border-line bg-surface"
                    role="dialog"
                    aria-modal="true"
                    aria-labelledby="new-order-address-title"
                  >
                    <FocusFirstInvalid
                      container_id="new-order-address-form"
                      request=address_focus_request.read_only()
                    />
                    <h3 id="new-order-address-title" class="mb-4 text-lg font-bold text-ink">
                      {move || i18n.text("ui-order-add-address")}
                    </h3>
                    <div class="grid gap-3 sm:grid-cols-2">
                      <TextInput
                        label="field-recipient-name"
                        value=recipient_name
                        kind="text"
                        required=true
                        error=Signal::derive(move || {
                          address_errors.get().get("recipient_name").cloned().unwrap_or_default()
                        })
                      />
                      <TextInput
                        label="field-phone"
                        value=phone
                        kind="tel"
                        required=true
                        error=Signal::derive(move || address_errors.get().get("phone").cloned().unwrap_or_default())
                      />
                      <TextInput
                        label="field-address-line"
                        value=address_line
                        kind="text"
                        required=true
                        error=Signal::derive(move || {
                          address_errors.get().get("address_line").cloned().unwrap_or_default()
                        })
                      />
                      <TextInput
                        label="field-city"
                        value=city
                        kind="text"
                        required=true
                        error=Signal::derive(move || address_errors.get().get("city").cloned().unwrap_or_default())
                      />
                    </div>
                    <Show when=move || !message.get().is_empty()>
                      <p class="mt-3 text-sm text-error" role="alert">
                        {move || i18n.error_text(&message.get())}
                      </p>
                    </Show>
                    <div class="flex gap-2 justify-end mt-5">
                      <button
                        type="button"
                        class=BUTTON_SECONDARY
                        disabled=saving_address
                        on:click=move |_| {
                          address_errors.set(BTreeMap::new());
                          new_address.set(false);
                        }
                      >
                        <X size=16 />
                        {move || i18n.text("ui-cancel")}
                      </button>
                      <button type="button" class=BUTTON_PRIMARY disabled=saving_address on:click=save_new_address>
                        <Save size=16 />
                        {move || i18n.text("ui-save-changes")}
                      </button>
                    </div>
                  </section>
                </div>
              </Show>
              <Show when=move || !new_address.get() && address.get().is_empty()>
                <p class="mt-2 mb-0 text-xs text-muted">
                  {move || { i18n.text_with_args("ui-order-saved-address", &[("address", saved_address.get_value())]) }}
                </p>
              </Show>
            </div>
          </div>
        </details>
        <For
          each=move || rows.get()
          key=|row| row.key
          children=move |row| {
            let field_error = move |field: &str| {
              let index = rows.with(|rows| rows.iter().position(|item| item.key == row.key));
              index
                .and_then(|index| { errors.get().get(&format!("items.{index}.{field}")).cloned() })
                .unwrap_or_default()
            };
            let quantity_focused = RwSignal::new(false);
            view! {
              <div
                id=format!("order-edit-row-{}", row.key)
                data-testid="order-edit-row"
                class=concat!(
                  "grid gap-3 items-end p-3 rounded-xl border border-line ",
                  "sm:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_auto] lg:grid-cols-[minmax(0,1fr)_18rem_auto]",
                )
              >
                <ReferenceSelectInput
                  label="ui-products"
                  path=Signal::derive(|| "/products?status=active".to_owned())
                  value=row.product
                  display_field="name"
                  secondary_field="sku"
                  placeholder="ui-select-record"
                  disabled=Signal::derive(move || saving.get())
                  error_inline=true
                  excluded_ids=Signal::derive(move || {
                    rows
                      .with(|rows| {
                        rows
                          .iter()
                          .filter(|other| other.key != row.key)
                          .map(|other| other.product.get())
                          .filter(|id| !id.is_empty())
                          .collect::<Vec<_>>()
                      })
                  })
                  error=Signal::derive(move || field_error("product_id"))
                />
                <label class="flex flex-col gap-2 font-semibold text-[13px] text-secondary">
                  <span class="flex flex-wrap gap-2 items-center">
                    {move || i18n.text("ui-quantity")} <crate::components::form_field::RequiredMarker />
                    <Show when=move || !field_error("quantity").is_empty()>
                      <small role="alert" class="text-xs font-medium text-error">
                        {move || i18n.error_text(&field_error("quantity"))}
                      </small>
                    </Show>
                  </span>
                  <input
                    type="text"
                    inputmode="numeric"
                    required
                    class="px-3 w-full h-10 rounded-lg border border-input-border bg-input text-ink"
                    disabled=saving
                    prop:value=move || {
                      let value = row.quantity.get();
                      if quantity_focused.get() { value } else { format_integer(&value) }
                    }
                    aria-invalid=move || { (!field_error("quantity").is_empty()).to_string() }
                    on:focus=move |_| quantity_focused.set(true)
                    on:blur=move |_| quantity_focused.set(false)
                    on:input=move |event| {
                      row.quantity.set(normalize_integer_input(&event_target_value(&event)));
                    }
                  />
                </label>
                <button
                  type="button"
                  class=BUTTON_DANGER
                  disabled=saving
                  on:click=move |_| {
                    rows.update(|rows| rows.retain(|item| item.key != row.key));
                    errors.set(BTreeMap::new());
                  }
                >
                  <Trash size=16 />
                  {move || i18n.text("ui-order-remove-item")}
                </button>
              </div>
            }
          }
        />
        <Show when=move || !message.get().is_empty()>
          <p role="alert" class="text-sm text-error">
            {move || i18n.error_text(&message.get())}
          </p>
        </Show>
      </form>
      <leptos::portal::Portal>
        <div
          class="fixed bottom-3 right-4 left-auto z-40 w-14"
          on:mouseenter=move |_| {
            fab_hover_epoch.update(|epoch| *epoch = epoch.wrapping_add(1));
            fab_hovered.set(true);
          }
          on:mouseleave=move |_| {
            fab_hovered.set(false);
            fab_hover_epoch.update(|epoch| *epoch = epoch.wrapping_add(1));
            let epoch = fab_hover_epoch.get_untracked();
            let _ = set_timeout_with_handle(
              move || {
                if fab_hover_epoch.get_untracked() == epoch && !fab_hovered.get_untracked() {
                  fab_open.set(false);
                }
              },
              std::time::Duration::from_millis(500),
            );
          }
          on:keydown=move |event: web_sys::KeyboardEvent| {
            if event.key() == "Escape" {
              fab_open.set(false);
            }
          }
        >
          <div class="relative">
            <div class=move || {
              let pointer_events = if fab_open.get() { "pointer-events-auto" } else { "pointer-events-none" };
              format!("absolute bottom-full right-0 pb-3 {pointer_events}")
            }>
              <div
                id="order-edit-speed-dial-actions"
                on:mouseenter=move |_| {
                  fab_hover_epoch.update(|epoch| *epoch = epoch.wrapping_add(1));
                  fab_hovered.set(true);
                }
                class=move || {
                  let visibility = if fab_open.get() {
                    "translate-y-0 scale-100 opacity-100"
                  } else {
                    "pointer-events-none translate-y-3 scale-95 opacity-0"
                  };
                  format!(
                    "flex w-46 flex-col items-stretch gap-2 rounded-2xl border border-line \
              bg-surface p-2 shadow-xl transition-all duration-200 {visibility}",
                  )
                }
                aria-hidden=move || (!fab_open.get()).to_string()
              >
                <button
                  type="button"
                  class=format!("{BUTTON_PRIMARY} w-full justify-start")
                  disabled=move || !fab_open.get() || saving.get() || rows.with(|rows| rows.len() >= 100)
                  on:click=move |_| {
                    add_product();
                    fab_open.set(false);
                  }
                >
                  <Plus size=16 />
                  {move || i18n.text("ui-add-product")}
                </button>
                <button
                  type="button"
                  class=format!("{BUTTON_SECONDARY} w-full justify-start")
                  disabled=move || !fab_open.get() || saving.get()
                  on:click=move |_| {
                    fab_open.set(false);
                    on_close.run(());
                  }
                >
                  <Undo2 size=16 />
                  {move || i18n.text("ui-order-discard-edit")}
                </button>
              </div>
            </div>
            <button
              type="button"
              class=concat!(
                "inline-flex justify-center items-center text-white rounded-full border shadow-lg transition ",
                "hover:scale-105 size-14 border-catalog-500 bg-catalog-500 hover:bg-catalog-600 ",
                "focus-visible:outline-2 ",
                "focus-visible:outline-offset-2 focus-visible:outline-accent",
              )
              aria-expanded=move || fab_open.get().to_string()
              aria-controls="order-edit-speed-dial-actions"
              aria-label=move || {
                i18n.text(if fab_open.get() { "ui-order-actions-close" } else { "ui-order-actions-open" })
              }
              on:click=move |_| {
                fab_open.update(|open| *open = !*open);
              }
            >
              <span class=move || {
                if fab_open.get() {
                  "rotate-45 transition-transform duration-200"
                } else {
                  "rotate-0 transition-transform duration-200"
                }
              }>
                <Plus size=24 />
              </span>
            </button>
          </div>
        </div>
      </leptos::portal::Portal>
    }
}
