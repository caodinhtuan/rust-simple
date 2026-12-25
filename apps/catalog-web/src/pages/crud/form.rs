use crate::api;
use crate::components::{
    autocomplete_select::AutocompleteSelect, button_styles::BUTTON_PRIMARY,
    button_styles::BUTTON_SECONDARY, focus_first_invalid::FocusFirstInvalid,
    form_field::FormField, page_header::PageHeader,
};
use crate::forms::{
    EntityConfig, FieldKind, default_values, entity_path, format_integer,
    make_body, normalize_integer_input, positive_id,
};
use crate::i18n::I18n;
use crate::pages::crud::helpers::{
    field_label_key, field_placeholder_key, form_values_from_record,
    status_label_key,
};
use crate::pages::crud::routes::{collection_route, detail_route};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::{use_navigate, use_params_map};
use lucide_leptos::{Plus, Save, Tag as TagIcon, X};
use serde_json::Value;
use std::collections::HashMap;

/// Dedicated create/edit form. Edit mode loads fresh detail data from the API.
#[component]
pub(crate) fn page(config: EntityConfig, editing: bool) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let params = use_params_map();
    let navigate = use_navigate();
    let config = StoredValue::new(config);
    let initial_values = default_values(&config.get_value().fields);
    let values = RwSignal::new(initial_values);
    let product_form = config.get_value().title == "Products";
    let available_tags = RwSignal::new(Vec::<(i64, String)>::new());
    let selected_tags = RwSignal::new(Vec::<i64>::new());
    let tags_catalog_loaded = RwSignal::new(true);
    let selected_tags_loaded = RwSignal::new(!product_form || !editing);
    let tag_load_error = RwSignal::new(String::new());
    let saved_product_id = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let record_loaded = RwSignal::new(!editing);
    let message = RwSignal::new(String::new());
    let field_errors = RwSignal::new(HashMap::<String, String>::new());
    let focus_invalid_request = RwSignal::new(0_u64);

    let scope = StoredValue::new(crate::request_scope::RequestScope::new());
    let reload = RwSignal::new(0u64);
    Effect::new(move |_| {
        reload.track();
        let ticket = scope.get_value().begin();
        let route_values = params.get();
        let record_id = route_values.get("id").unwrap_or_default();
        let parent_id = route_values.get("customer_id").unwrap_or_default();
        if editing {
            record_loaded.set(false);
            if product_form {
                selected_tags_loaded.set(false);
            }
            tag_load_error.set(String::new());
            if !positive_id(&record_id) {
                busy.set(false);
                message.set(i18n.text("ui-select-valid-id"));
                return;
            }
            if config.get_value().parented && !positive_id(&parent_id) {
                busy.set(false);
                message.set(i18n.text("ui-enter-valid-customer-id"));
                return;
            }
            message.set(String::new());
            field_errors.set(HashMap::new());
            busy.set(true);
            let path = entity_path(&config.get_value(), &parent_id, &record_id);
            spawn_local(async move {
                let response =
                    api::get_for_scope::<Value>(&path, &ticket).await;
                if !ticket.is_current() {
                    return;
                }
                match response {
                    Ok(record) => {
                        record_loaded.set(true);
                        values.set(form_values_from_record(
                            &config.get_value().fields,
                            &record,
                        ));
                        if product_form {
                            let tags = api::get_for_scope::<Vec<Value>>(
                                &format!("/products/{record_id}/tags"),
                                &ticket,
                            )
                            .await;
                            if !ticket.is_current() {
                                return;
                            }
                            match tags {
                                Ok(tags) => {
                                    available_tags.set(
                                        tags.iter()
                                            .filter_map(|tag| {
                                                Some((
                                                    tag["id"].as_i64()?,
                                                    tag["name"]
                                                        .as_str()?
                                                        .to_owned(),
                                                ))
                                            })
                                            .collect(),
                                    );
                                    selected_tags.set(
                                        tags.iter()
                                            .filter_map(|tag| {
                                                tag["id"].as_i64()
                                            })
                                            .collect(),
                                    );
                                    selected_tags_loaded.set(true);
                                    if tags_catalog_loaded.get() {
                                        tag_load_error.set(String::new());
                                    }
                                }
                                Err(error) => tag_load_error.set(error),
                            }
                        } else {
                            message.set(String::new());
                        }
                    }
                    Err(error) => message.set(error),
                }
                busy.set(false);
            });
        }
    });

    let route_parent =
        move || params.get().get("customer_id").unwrap_or_default();
    let route_id = move || params.get().get("id").unwrap_or_default();
    let collection =
        move || collection_route(&config.get_value(), &route_parent());
    let cancel_navigate = navigate.clone();
    let title = Signal::derive(move || {
        let resource =
            i18n.text(crate::pages::crud::helpers::resource_title_key(
                config.get_value().title,
            ));
        i18n.text_with_args(
            "ui-record-form-title",
            &[
                ("mode", if editing { "edit" } else { "create" }.to_owned()),
                ("resource", resource),
            ],
        )
    });
    let description = Signal::derive(move || {
        i18n.text(crate::pages::crud::helpers::resource_description(
            config.get_value().title,
        ))
    });
    let on_submit = move |event: web_sys::SubmitEvent| {
        event.prevent_default();
        let config = config.get_value();
        let current_values = values.get();
        let required_errors = config
            .fields
            .iter()
            .filter(|field| {
                let required = match field.kind {
                    FieldKind::Text
                    | FieldKind::Integer
                    | FieldKind::Select(_) => true,
                    FieldKind::OptionalText => false,
                    FieldKind::ReferenceSelect(_, optional) => !optional,
                };
                required
                    && current_values
                        .get(field.name)
                        .is_none_or(|value| value.trim().is_empty())
            })
            .map(|field| {
                (
                    field.name.to_owned(),
                    i18n.text_with_args(
                        "ui-field-required",
                        &[("field", i18n.text(field_label_key(field.name)))],
                    ),
                )
            })
            .collect::<HashMap<_, _>>();
        field_errors.set(required_errors.clone());
        message.set(String::new());
        if !required_errors.is_empty() {
            focus_invalid_request
                .update(|request| *request = request.wrapping_add(1));
            return;
        }
        let body = match make_body(&config.fields, &current_values) {
            Ok(body) => body,
            Err(error) => {
                let localized_error = i18n.text_with_args(
                    error.message_id,
                    &[("field", i18n.text(field_label_key(error.field)))],
                );
                field_errors.update(|errors| {
                    errors.insert(
                        error.field.to_owned(),
                        localized_error.clone(),
                    );
                });
                focus_invalid_request
                    .update(|request| *request = request.wrapping_add(1));
                message.set(localized_error);
                return;
            }
        };
        let partial_id = saved_product_id.get();
        let updating = editing || (product_form && partial_id.is_some());
        let record_id = partial_id.unwrap_or_else(route_id);
        let parent_id = route_parent();
        if !record_loaded.get() {
            return;
        }
        let tag_ids = selected_tags.get();
        if product_form
            && (!tags_catalog_loaded.get() || !selected_tags_loaded.get())
        {
            tag_load_error.set(i18n.text("ui-product-tags-loading"));
            return;
        }
        if config.parented && !positive_id(&parent_id) {
            message.set(i18n.text("ui-enter-valid-customer-id"));
            return;
        }
        if updating && !positive_id(&record_id) {
            message.set(i18n.text("ui-select-valid-id"));
            return;
        }
        let detail = entity_path(&config, &parent_id, &record_id);
        let collection_path = if config.parented {
            format!("{}/{}/addresses", config.path, parent_id)
        } else {
            config.path.to_owned()
        };
        busy.set(true);
        let navigate = navigate.clone();
        let ticket = scope.get_value().begin();
        spawn_local(async move {
            let result = if updating {
                api::put_validated::<_, Value>(&detail, &body).await
            } else {
                api::post_validated::<_, Value>(&collection_path, &body).await
            };
            if !ticket.is_current() {
                return;
            }
            match result {
                Ok(response) => {
                    let saved_id = response["id"]
                        .as_i64()
                        .map(|id| id.to_string())
                        .unwrap_or(record_id);
                    if product_form {
                        let tags_path = format!("/products/{saved_id}/tags");
                        let saved_tags = api::put::<_, Vec<Value>>(
                            &tags_path,
                            &serde_json::json!({ "tag_ids": tag_ids }),
                        )
                        .await;
                        if !ticket.is_current() {
                            return;
                        }
                        if let Err(error) = saved_tags {
                            saved_product_id.set(Some(saved_id));
                            message.set(i18n.text_with_args(
                                "ui-product-tags-save-error",
                                &[
                                    (
                                        "message",
                                        i18n.text(
                                            "ui-product-saved-tags-failed",
                                        ),
                                    ),
                                    ("error", i18n.error_text(&error)),
                                ],
                            ));
                            busy.set(false);
                            return;
                        }
                    }
                    busy.set(false);
                    navigate(
                        &detail_route(&config, &parent_id, &saved_id),
                        Default::default(),
                    );
                    return;
                }
                Err(error) => {
                    let has_field_errors = !error.fields.is_empty();
                    if has_field_errors {
                        focus_invalid_request.update(|request| {
                            *request = request.wrapping_add(1)
                        });
                    }
                    field_errors.set(error.fields.into_iter().collect());
                    if !has_field_errors {
                        message.set(error.message);
                    }
                }
            }
            busy.set(false);
        });
    };

    view! {
      <section class=concat!(
        "overflow-y-auto p-5 mx-auto h-full min-h-0 rounded-2xl border border-line bg-surface ",
        "shadow-[0_12px_35px_#0000000a] max-[760px]:p-3",
      )>
        <PageHeader title description action=().into_any() />
        <Show when=move || !message.get().is_empty()>
          <p
            class="py-2 px-3 mb-4 text-sm rounded-lg border border-stock-danger-border bg-error-bg text-error"
            role="alert"
          >
            {move || i18n.error_text(&message.get())}
            <Show
              when=move || editing && !record_loaded.get()
              fallback=move || {
                view! {
                  <button type="submit" form="catalog-record-form" class="ml-2 underline" disabled=move || busy.get()>
                    {move || i18n.text("ui-retry")}
                  </button>
                }
              }
            >
              <button
                type="button"
                class="ml-2 underline"
                disabled=move || busy.get()
                on:click=move |_| reload.update(|v| *v += 1)
              >
                {move || i18n.text("ui-retry")}
              </button>
            </Show>
          </p>
        </Show>
        <Show when=move || saved_product_id.get().is_some()>
          <a
            class=concat!(
              "inline-flex py-2 px-3 mb-4 text-sm font-semibold rounded-lg border border-line bg-surface text-accent ",
              "hover:bg-surface-muted",
            )
            href=move || { format!("/products/{}/edit", saved_product_id.get().unwrap_or_default()) }
          >
            {move || i18n.text("ui-open-saved-product")}
          </a>
        </Show>
        <form id="catalog-record-form" class="grid grid-cols-1 gap-3 sm:grid-cols-2" novalidate on:submit=on_submit>
          <FocusFirstInvalid container_id="catalog-record-form" request=focus_invalid_request.read_only() />
          <For
            each=move || config.get_value().fields
            key=|field| field.name
            children=move |field| {
              let field_name = field.name.to_owned();
              let error_field_name = field_name.clone();
              let field_label = field_label_key(field.name);
              let read_key = field_name.clone();
              let field_error = Signal::derive(move || {
                field_errors.with(|errors| { errors.get(&error_field_name).cloned().unwrap_or_default() })
              });
              let field_invalid = Signal::derive(move || !field_error.get().is_empty());
              let current = move || { values.get().get(&read_key).cloned().unwrap_or_default() };
              match field.kind {
                FieldKind::ReferenceSelect(path, optional) => {
                  let selected_key = field_name.clone();
                  let selected = Signal::derive(move || {
                    values.get().get(&selected_key).cloned().unwrap_or_default()
                  });
                  let on_change = Callback::new(move |selected| {
                    set_field(values, field_name.clone(), selected);
                    field_errors
                      .update(|errors| {
                        errors.remove(&field_name);
                      });
                  });
                  view! {
                    <FormField
                      label=Signal::derive(move || i18n.text(field_label))
                      required=!optional
                      error=field_error
                    >
                      <crate::components::remote_select::RemoteSelect
                        label=Signal::derive(move || i18n.text(field_label))
                        path=Signal::derive(move || path.to_owned())
                        selected
                        on_change
                        placeholder=Signal::derive(move || { i18n.text("ui-search-related-record") })
                        required=!optional
                        disabled=Signal::derive(move || { busy.get() || !record_loaded.get() })
                        invalid=field_invalid
                      />
                    </FormField>
                  }
                    .into_any()
                }
                FieldKind::Select(choices) => {
                  view! {
                    <FormField label=Signal::derive(move || i18n.text(field_label)) required=true error=field_error>
                      <AutocompleteSelect
                        label=Signal::derive(move || i18n.text(field_label))
                        options=Signal::derive(move || {
                          choices
                            .iter()
                            .map(|choice| { (choice.to_string(), i18n.text(status_label_key(choice))) })
                            .collect()
                        })
                        selected=Signal::derive(current)
                        on_change=Callback::new(move |selected| {
                          set_field(values, field_name.clone(), selected);
                          field_errors
                            .update(|errors| {
                              errors.remove(&field_name);
                            });
                        })
                        placeholder=Signal::derive(move || { i18n.text("ui-search-options") })
                        required=true
                        disabled=Signal::derive(move || { busy.get() || !record_loaded.get() })
                        invalid=field_invalid
                      />
                    </FormField>
                  }
                    .into_any()
                }
                kind => {
                  let required = matches!(kind, FieldKind::Text | FieldKind::Integer);
                  let integer_field = matches!(kind, FieldKind::Integer);
                  let focused = RwSignal::new(false);
                  let placeholder_key = field_placeholder_key(field.name);
                  view! {
                    <FormField label=Signal::derive(move || i18n.text(field_label)) required=required error=field_error>
                      <input
                        disabled=move || busy.get() || !record_loaded.get()
                        data-testid=format!("field-{}", field_name)
                        class=concat!(
                          "py-2.5 px-3 rounded-lg border border-input-border bg-input text-ink ",
                          "placeholder:text-muted",
                        )
                        class:border-red-400=move || field_invalid.get()
                        class:ring-1=move || field_invalid.get()
                        class:ring-red-300=move || field_invalid.get()
                        aria-invalid=move || field_invalid.get().to_string()
                        type="text"
                        inputmode=if integer_field { "numeric" } else { "text" }
                        required=required
                        placeholder=move || {
                          if placeholder_key.is_empty() { String::new() } else { i18n.text(placeholder_key) }
                        }
                        prop:value=move || {
                          let value = current();
                          if integer_field && !focused.get() { format_integer(&value) } else { value }
                        }
                        on:focus=move |_| focused.set(true)
                        on:blur=move |_| focused.set(false)
                        on:input=move |event| {
                          let value = event_target_value(&event);
                          let value = if integer_field { normalize_integer_input(&value) } else { value };
                          set_field(values, field_name.clone(), value);
                          field_errors
                            .update(|errors| {
                              errors.remove(&field_name);
                            });
                        }
                      />
                    </FormField>
                  }
                    .into_any()
                }
              }
            }
          />
          <Show when=move || product_form>
            <section
              class="col-span-full p-4 rounded-xl border border-line bg-surface-muted/50"
              aria-labelledby="product-tags-heading"
            >
              <div class="flex flex-wrap gap-2 justify-between items-start mb-3">
                <div>
                  <h2 id="product-tags-heading" class="text-sm font-bold text-ink">
                    {move || i18n.text("ui-product-tags")}
                  </h2>
                  <p class="mt-1 text-xs text-muted">{move || i18n.text("ui-product-tags-help")}</p>
                </div>
                <span class="py-1 px-2.5 text-xs font-semibold rounded-full bg-surface text-secondary">
                  {move || {
                    i18n.text_with_args("ui-selected-tags-count", &[("count", selected_tags.get().len().to_string())])
                  }}
                </span>
              </div>
              <Show when=move || !tag_load_error.get().is_empty()>
                <p
                  class="py-2 px-3 mb-3 text-xs rounded-lg border border-stock-danger-border bg-error-bg text-error"
                  role="alert"
                >
                  {move || i18n.error_text(&tag_load_error.get())}
                  <button
                    type="button"
                    class="ml-2 underline"
                    disabled=move || busy.get()
                    on:click=move |_| reload.update(|value| *value += 1)
                  >
                    {move || i18n.text("ui-retry")}
                  </button>
                </p>
              </Show>
              <div class="flex flex-wrap gap-2 mb-3 min-h-9">
                <For
                  each=move || selected_tags.get()
                  key=|id| *id
                  children=move |id| {
                    let label = available_tags
                      .get()
                      .iter()
                      .find(|(tag_id, _)| *tag_id == id)
                      .map(|(_, name)| name.clone())
                      .unwrap_or_else(|| format!("#{id}"));
                    let remove_label = label.clone();
                    view! {
                      <span class=concat!(
                        "inline-flex gap-1 items-center py-1 pr-1 pl-3 text-xs font-semibold rounded-full border ",
                        "border-catalog-100 bg-catalog-50 text-catalog-600",
                      )>
                        <TagIcon size=12 />
                        {label}
                        <button
                          type="button"
                          disabled=move || busy.get()
                          class=concat!(
                            "grid place-items-center rounded-full cursor-pointer size-6 text-catalog-600 ",
                            "hover:bg-catalog-100",
                          )
                          aria-label=move || {
                            i18n.text_with_args("ui-remove-tag-label", &[("tag", remove_label.clone())])
                          }
                          on:click=move |_| {
                            selected_tags.update(|selected| { selected.retain(|selected_id| *selected_id != id) })
                          }
                        >
                          <X size=14 />
                        </button>
                      </span>
                    }
                  }
                />
                <Show when=move || selected_tags.get().is_empty()>
                  <span class="py-1.5 text-xs text-muted">{move || i18n.text("ui-no-tags-selected")}</span>
                </Show>
              </div>
              <crate::components::remote_select::RemoteSelect
                label=Signal::derive(move || i18n.text("ui-search-tags"))
                path=Signal::derive(|| "/tags".to_owned())
                hide_empty=true
                excluded_ids=Signal::derive(move || {
                  selected_tags.with(|tags| tags.iter().map(i64::to_string).collect())
                })
                selected=Signal::derive(String::new)
                on_change=Callback::new(move |id: String| {
                  if let Ok(id) = id.parse::<i64>() {
                    selected_tags
                      .update(|tags| {
                        if !tags.contains(&id) {
                          tags.push(id);
                        }
                      });
                  }
                })
                on_record=Callback::new(move |(id, label): (String, String)| {
                  if let Ok(id) = id.parse::<i64>() {
                    available_tags
                      .update(|tags| {
                        tags.retain(|(key, _)| *key != id);
                        tags.push((id, label));
                      });
                  }
                })
                placeholder=Signal::derive(move || i18n.text("ui-search-tags"))
                required=false
                disabled=Signal::derive(move || busy.get() || !record_loaded.get())
              />
            </section>
          </Show>
          <div class="flex col-span-full gap-2 justify-end pt-4 border-t border-line-soft">
            <button
              type="button"
              class=BUTTON_SECONDARY
              disabled=move || busy.get() || !record_loaded.get()
              on:click=move |_| {
                if editing {
                  cancel_navigate(&detail_route(&config.get_value(), &route_parent(), &route_id()), Default::default());
                } else {
                  cancel_navigate(&collection(), Default::default());
                }
              }
            >
              <X size=16 />
              {move || i18n.text("ui-cancel")}
            </button>
            <button
              type="submit"
              class=BUTTON_PRIMARY
              disabled=move || {
                busy.get() || !record_loaded.get()
                  || (product_form && (!tags_catalog_loaded.get() || !selected_tags_loaded.get()))
              }
            >
              {move || {
                if busy.get() {
                  view! {
                    <span
                      class="rounded-full border-2 animate-spin size-4 border-white/30 border-t-white"
                      aria-hidden="true"
                    ></span>
                  }
                    .into_any()
                } else if editing || saved_product_id.get().is_some() {
                  view! { <Save size=16 /> }.into_any()
                } else {
                  view! { <Plus size=16 /> }.into_any()
                }
              }}
              {move || {
                if busy.get() {
                  i18n.text("ui-loading")
                } else if editing || saved_product_id.get().is_some() {
                  i18n.text("ui-save-changes")
                } else {
                  i18n.text("ui-create-record")
                }
              }}
            </button>
          </div>
        </form>
      </section>
    }
}

fn set_field(
    values: RwSignal<HashMap<String, String>>,
    field: String,
    value: String,
) {
    values.update(|current| {
        current.insert(field, value);
    });
}
