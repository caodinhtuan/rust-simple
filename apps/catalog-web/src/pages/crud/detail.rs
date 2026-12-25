use crate::api;
use crate::components::{
    back_button::BackButton, confirm_dialog::ConfirmDialog,
    page_header::PageHeader,
};
use crate::forms::{EntityConfig, entity_path, positive_id};
use crate::i18n::I18n;
use crate::pages::crud::helpers::{
    column_label_key, display_cell, resource_description, resource_title_key,
};
use crate::pages::crud::routes::{
    collection_route, customer_addresses_route, edit_route,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::{use_navigate, use_params_map};
use lucide_leptos::{MapPin, Pencil, Tag, Trash};
use serde_json::Value;
use std::collections::HashMap;

/// Follow the form's business field order, then extra details and audit fields.
fn ordered_fields(config: &EntityConfig, record: &Value) -> Vec<String> {
    let mut fields = record
        .as_object()
        .map(|object| object.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    fields.sort_by_key(|field| match field.as_str() {
        "id" => (2, 0),
        "created_at" => (2, 1),
        "updated_at" => (2, 2),
        name => config
            .fields
            .iter()
            .position(|candidate| candidate.name == name)
            .map_or((1, 0), |position| (0, position)),
    });
    fields
}

/// Read-only detail screen with separate edit and confirmed-delete actions.
#[component]
pub(crate) fn page(config: EntityConfig) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let params = use_params_map();
    let navigate = use_navigate();
    let config = StoredValue::new(config);
    let record = RwSignal::new(None::<Value>);
    let related_names = RwSignal::new(HashMap::<String, String>::new());
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let delete_open = RwSignal::new(false);
    let delete_error = RwSignal::new(String::new());

    let scope = StoredValue::new(crate::request_scope::RequestScope::new());
    let reload = RwSignal::new(0u64);
    Effect::new(move |_| {
        reload.track();
        let ticket = scope.get_value().begin();
        let values = params.get();
        let record_id = values.get("id").unwrap_or_default();
        let parent_id = values.get("customer_id").unwrap_or_default();
        if !positive_id(&record_id)
            || (config.get_value().parented && !positive_id(&parent_id))
        {
            record.set(None);
            busy.set(false);
            related_names.set(HashMap::new());
            error.set(i18n.text(if config.get_value().parented {
                "ui-enter-valid-customer-id"
            } else {
                "ui-select-valid-id"
            }));
            return;
        }
        error.set(String::new());
        busy.set(true);
        let path = entity_path(&config.get_value(), &parent_id, &record_id);
        spawn_local(async move {
            let result = api::get_for_scope::<Value>(&path, &ticket).await;
            if !ticket.is_current() {
                return;
            }
            match result {
                Ok(value) => {
                    let mut names = HashMap::new();
                    if let Some(fields) = value.as_object() {
                        for (field, identifier) in fields {
                            let Some(id) = identifier.as_i64() else {
                                continue;
                            };
                            let endpoint = match field.as_str() {
                                "category_id" => Some("/categories"),
                                "brand_id" => Some("/brands"),
                                "customer_id" => Some("/customers"),
                                "warehouse_id" => Some("/warehouses"),
                                "product_id" => Some("/products"),
                                _ => None,
                            };
                            let related_path = if field == "address_id" {
                                value["customer_id"].as_i64().map(|customer_id| {
                                    format!("/customers/{customer_id}/addresses/{id}")
                                })
                            } else {
                                endpoint
                                    .map(|endpoint| format!("{endpoint}/{id}"))
                            };
                            if let Some(related_path) = related_path {
                                let related = api::get_for_scope::<Value>(
                                    &related_path,
                                    &ticket,
                                )
                                .await;
                                if !ticket.is_current() {
                                    return;
                                }
                                match related {
                                    Ok(related) => {
                                        let label = [
                                            "name",
                                            "full_name",
                                            "address_line",
                                            "code",
                                            "sku",
                                        ]
                                        .iter()
                                        .find_map(|key| related[*key].as_str())
                                        .map(str::to_owned);
                                        if let Some(label) = label {
                                            names.insert(field.clone(), label);
                                        }
                                    }
                                    Err(message) => error.set(message),
                                }
                            }
                        }
                    }
                    if !ticket.is_current() {
                        return;
                    }
                    related_names.set(names);
                    record.set(Some(value));
                }
                Err(message) => {
                    record.set(None);
                    error.set(message);
                }
            }
            busy.set(false);
        });
    });

    let route_parent =
        move || params.get().get("customer_id").unwrap_or_default();
    let record_id = move || params.get().get("id").unwrap_or_default();
    let back_to_list = {
        let navigate = navigate.clone();
        Callback::new(move |_| {
            navigate(
                &collection_route(&config.get_value(), &route_parent()),
                Default::default(),
            );
        })
    };
    let header_action = {
        let navigate_edit = navigate.clone();
        let navigate_addresses = navigate.clone();
        let open_addresses = Callback::new(move |_| {
            navigate_addresses(
                &customer_addresses_route(&record_id()),
                Default::default(),
            );
        });
        view! {
          <div class="flex flex-wrap gap-2">
            <BackButton on_click=back_to_list />
            <Show when=move || { config.get_value().title == "Customers" && record.get().is_some() }>
              <button
                type="button"
                class=concat!(
                  "inline-flex gap-2 items-center py-2 px-3 text-sm font-semibold rounded-lg border ",
                  "border-linebg-surface text-ink transitionhover:border-accent/40 hover:bg-accent-soft ",
                  "hover:text-accent",
                )
                on:click=move |_| open_addresses.run(())
              >
                <MapPin size=16 />
                <span>{move || i18n.text("ui-manage-customer-addresses")}</span>
              </button>
            </Show>
            <button
              type="button"
              class=concat!(
                "inline-flex gap-2 items-center py-2 px-3 text-sm font-semibold text-white rounded-lg border ",
                "border-catalog-500 bg-catalog-500 hover:bg-catalog-600",
              )
              on:click=move |_| navigate_edit(
                &edit_route(&config.get_value(), &route_parent(), &record_id()),
                Default::default(),
              )
            >
              <Pencil size=16 />
              {move || i18n.text("ui-edit")}
            </button>
            <button
              type="button"
              class=concat!(
                "inline-flex gap-2 items-center py-2 px-3 text-sm font-semibold text-white bg-red-700 rounded-lg ",
                "border border-red-700 hover:bg-red-800 disabled:opacity-50",
              )
              disabled=busy
              on:click=move |_| {
                delete_error.set(String::new());
                delete_open.set(true);
              }
            >
              <Trash size=16 />
              {move || i18n.text("ui-delete-record")}
            </button>
          </div>
        }
        .into_any()
    };
    let title = Signal::derive(move || {
        let entity = i18n.text(resource_title_key(config.get_value().title));
        match record.get().as_ref().and_then(|value| value["id"].as_i64()) {
            Some(id) => i18n.text_with_args(
                "ui-resource-number",
                &[("resource", entity), ("id", id.to_string())],
            ),
            None => entity,
        }
    });
    let description = Signal::derive(move || {
        i18n.text(resource_description(config.get_value().title))
    });
    let delete_confirm = {
        let navigate = navigate.clone();
        Callback::new(move |_| {
            let current_id = record_id();
            let parent_id = route_parent();
            if !positive_id(&current_id) {
                delete_error.set(i18n.text("ui-select-valid-id"));
                return;
            }
            busy.set(true);
            delete_error.set(String::new());
            let path =
                entity_path(&config.get_value(), &parent_id, &current_id);
            let navigate = navigate.clone();
            let ticket = scope.get_value().begin();
            spawn_local(async move {
                let result = api::delete(&path).await;
                if !ticket.is_current() {
                    return;
                }
                busy.set(false);
                match result {
                    Ok(()) => {
                        delete_open.set(false);
                        navigate(
                            &collection_route(&config.get_value(), &parent_id),
                            Default::default(),
                        );
                    }
                    Err(message) => delete_error.set(message),
                }
            });
        })
    };
    let cancel_delete = Callback::new(move |_| {
        if !busy.get() {
            delete_open.set(false);
            delete_error.set(String::new());
        }
    });

    view! {
      <section class=concat!(
        "overflow-y-auto p-5 mx-auto h-full min-h-0 rounded-2xl bg-surface shadow-[0_12px_35px_#0000000a] ",
        "max-[760px]:p-3",
      )>
        <PageHeader title description action=header_action />
        <Show when=move || busy.get()>
          <p
            class="py-2 px-3 text-sm rounded-lg border border-line bg-surface-muted text-muted"
            role="status"
            aria-live="polite"
          >
            {move || i18n.text("ui-loading")}
          </p>
        </Show>
        <Show when=move || !error.get().is_empty()>
          <p class="py-2 px-3 text-sm rounded-lg border border-stock-danger-border bg-error-bg text-error" role="alert">
            {move || i18n.error_text(&error.get())}
            <button type="button" class="ml-2 underline" on:click=move |_| reload.update(|v| *v += 1)>
              {move || i18n.text("ui-retry")}
            </button>
          </p>
        </Show>
        {move || {
          record
            .get()
            .map(|record| {
              let fields = ordered_fields(&config.get_value(), &record);
              view! {
                <dl class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  <For
                    each=move || fields.clone()
                    key=|field| field.clone()
                    children={
                      let record = record.clone();
                      move |field| {
                        let label_key = column_label_key(&field);
                        let raw_value = record[&field].clone();
                        let related_names = related_names;
                        let value_field = field.clone();
                        let value_data = raw_value.clone();
                        let value = move || {
                          related_names
                            .get()
                            .get(&value_field)
                            .cloned()
                            .unwrap_or_else(|| display_cell(&value_field, &value_data, &i18n.locale()))
                        };
                        if field == "tags" {
                          let tags = raw_value.as_array().cloned().unwrap_or_default();
                          view! {
                            <div class="p-4 rounded-xl border border-line bg-surface-muted">
                              <dt class="mb-2 text-xs font-bold tracking-wide uppercase text-muted">
                                {move || i18n.text(label_key)}
                              </dt>
                              <dd class="flex flex-wrap gap-2 m-0">
                                {tags
                                  .into_iter()
                                  .map(|tag| {
                                    view! {
                                      <span class=concat!(
                                        "inline-flex gap-1.5 items-center py-1 px-3 text-xs font-semibold ",
                                        "rounded-full border border-catalog-100 bg-catalog-50 text-catalog-600",
                                      )>
                                        <Tag size=12 />
                                        {tag["name"].as_str().unwrap_or_default().to_owned()}
                                      </span>
                                    }
                                  })
                                  .collect_view()}
                              </dd>
                            </div>
                          }
                            .into_any()
                        } else {
                          view! {
                            <div class="p-4 rounded-xl border border-line bg-surface-muted">
                              <dt class="mb-1 text-xs font-bold tracking-wide uppercase text-muted">
                                {move || i18n.text(label_key)}
                              </dt>
                              <dd class="m-0 text-sm font-medium break-words text-ink">{value}</dd>
                            </div>
                          }
                            .into_any()
                        }
                      }
                    }
                  />
                </dl>
              }
            })
        }}
        <ConfirmDialog
          open=delete_open.read_only()
          busy=busy.read_only()
          title=Signal::derive(move || i18n.text("ui-delete-dialog-title"))
          message=Signal::derive(move || i18n.text("ui-delete-confirm"))
          confirm_label=Signal::derive(move || i18n.text("ui-delete-record"))
          destructive=Signal::derive(|| true)
          error=delete_error.into()
          on_cancel=cancel_delete
          on_confirm=delete_confirm
        />
      </section>
    }
}
