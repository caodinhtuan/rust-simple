//! Server searched, bounded relationship picker. Selected IDs are hydrated separately.
use super::autocomplete_select::AutocompleteSelect;
use crate::{
    api, forms::encode_query_value, i18n::I18n, request_scope::RequestScope,
};
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
#[derive(Clone, Debug, Deserialize)]
pub struct LookupRow {
    pub id: i64,
    pub label: String,
}
#[derive(Deserialize)]
struct LookupPage {
    data: Vec<LookupRow>,
    pagination: Meta,
}
#[derive(Deserialize)]
struct Meta {
    total: Option<i64>,
    #[serde(default)]
    has_more: Option<bool>,
}

#[derive(Clone)]
enum SelectedRecordError {
    Missing,
    Request(String),
}

/// Convert existing REST reference paths into the dedicated lookup contract.
pub fn lookup_path(path: &str) -> String {
    let (base, query) = path.split_once('?').unwrap_or((path, ""));
    let resource = base.rsplit('/').next().unwrap_or_default();
    let mut out = format!("/lookups/{resource}?");
    if resource == "addresses" {
        let parent = base.split('/').rev().nth(1).unwrap_or_default();
        out.push_str(&format!("customer_id={parent}&"));
    }
    for item in query.split('&').filter(|s| s.starts_with("status=")) {
        out.push_str(item);
        out.push('&');
    }
    out
}
#[component]
pub fn remote_select(
    path: Signal<String>,
    selected: Signal<String>,
    on_change: Callback<String>,
    placeholder: Signal<String>,
    label: Signal<String>,
    required: bool,
    disabled: Signal<bool>,
    #[prop(optional)] invalid: Option<Signal<bool>>,
    #[prop(optional)] on_record: Option<Callback<(String, String)>>,
    #[prop(optional)] empty_label: Option<Signal<String>>,
    /// Additive pickers (e.g. product tags) have no selectable "None" record.
    #[prop(optional)]
    hide_empty: bool,
    #[prop(optional)] excluded_ids: Option<Signal<Vec<String>>>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let input_ref = NodeRef::<leptos::html::Input>::new();
    let focus_input = move || {
        if let Some(input) = input_ref.get() {
            let _ = input.focus();
        }
    };
    let search = RwSignal::new(String::new());
    let page = RwSignal::new(1u32);
    let rows = RwSignal::new(Vec::<(String, String)>::new());
    let selected_row = RwSignal::new(None::<(String, String)>);
    let has_more = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(String::new());
    let retry = RwSignal::new(0u64);
    let selected_error = RwSignal::new(None::<SelectedRecordError>);
    let selected_retry = RwSignal::new(0u64);
    let previous_base = StoredValue::new(String::new());
    let scope = StoredValue::new(RequestScope::new());
    let selected_scope = StoredValue::new(RequestScope::new());
    Effect::new(move |_| {
        let base = path.get();
        let query = search.get();
        let current_page = page.get();
        retry.track();
        let ticket = scope.get_value().begin();
        if previous_base.get_value() != base {
            previous_base.set_value(base.clone());
            rows.set(vec![]);
            has_more.set(false);
            error.set(String::new());
            if current_page != 1 || !query.is_empty() {
                page.set(1);
                search.set(String::new());
                busy.set(!base.is_empty());
                return;
            }
        }
        if base.is_empty() {
            rows.set(vec![]);
            has_more.set(false);
            error.set(String::new());
            busy.set(false);
            return;
        }
        busy.set(true);
        error.set(String::new());
        if current_page == 1 {
            rows.set(vec![]);
            has_more.set(false);
        }
        let url = format!(
            "{}q={}&page={current_page}&per_page=20&count=false",
            lookup_path(&base),
            encode_query_value(query.trim())
        );
        set_timeout(
            move || {
                if !ticket.is_current() {
                    return;
                }
                spawn_local(async move {
                    let response =
                        api::get_for_scope::<LookupPage>(&url, &ticket).await;
                    if !ticket.is_current() {
                        return;
                    }
                    match response {
                        Ok(result) => {
                            let values = result
                                .data
                                .into_iter()
                                .map(|r| (r.id.to_string(), r.label))
                                .collect::<Vec<_>>();
                            if current_page == 1 {
                                rows.set(values);
                            } else {
                                rows.update(|rows| rows.extend(values));
                            }
                            has_more.set(
                                result.pagination.has_more.unwrap_or_else(
                                    || {
                                        i64::from(current_page) * 20
                                            < result
                                                .pagination
                                                .total
                                                .unwrap_or(0)
                                    },
                                ),
                            );
                        }
                        Err(message) => error.set(message),
                    }
                    busy.set(false);
                });
            },
            std::time::Duration::from_millis(300),
        );
    });
    Effect::new(move |_| {
        let id = selected.get();
        let base = path.get();
        selected_retry.track();
        selected_error.set(None);
        let ticket = selected_scope.get_value().begin();
        selected_row.set(None);
        if id.is_empty() || base.is_empty() {
            return;
        }
        spawn_local(async move {
            let response = api::get_for_scope::<LookupPage>(
                &format!(
                    "{}ids={}&per_page=1",
                    lookup_path(&base),
                    encode_query_value(&id)
                ),
                &ticket,
            )
            .await;
            if !ticket.is_current() {
                return;
            }
            match response {
                Ok(response) => {
                    if let Some(row) = response.data.into_iter().next() {
                        selected_row.set(Some((row.id.to_string(), row.label)));
                    } else {
                        selected_error.set(Some(SelectedRecordError::Missing));
                    }
                }
                Err(message) => selected_error
                    .set(Some(SelectedRecordError::Request(message))),
            }
        });
    });
    let options = Signal::derive(move || {
        let mut result = rows.get();
        if let Some(row) = selected_row.get()
            && search.with(|value| value.trim().is_empty())
            && !result.iter().any(|(id, _)| *id == row.0)
        {
            result.push(row);
        }
        if let Some(excluded) = excluded_ids {
            excluded.with(|ids| result.retain(|(id, _)| !ids.contains(id)));
        }
        if !required && !hide_empty {
            result.insert(
                0,
                (
                    String::new(),
                    empty_label.map_or_else(
                        || i18n.text("ui-none"),
                        |label| label.get(),
                    ),
                ),
            );
        }
        result
    });
    view! {
      <div aria-busy=move || busy.get().to_string()>
        <AutocompleteSelect
          options
          selected
          placeholder
          label
          input_ref
          required
          disabled
          invalid=Signal::derive(move || invalid.is_some_and(|value| value.get()))
          remote=true
          loading=busy.read_only().into()
          failed=Signal::derive(move || !error.get().is_empty())
          on_search=Callback::new(move |query: String| {
            search.set(query);
            page.set(1);
          })
          on_change=Callback::new(move |id: String| {
            if let Some(on_record) = on_record
              && let Some(row) = options.with(|rows| rows.iter().find(|(key, _)| *key == id).cloned())
            {
              on_record.run(row);
            }
            on_change.run(id);
          })
        >
          <div class="py-1 px-2 border-t border-line-soft" on:mousedown=|event| event.prevent_default()>
            <Show when=move || busy.get()>
              <small role="status" class="text-muted">
                {move || i18n.text("ui-loading-options")}
              </small>
            </Show>
            <Show when=move || !error.get().is_empty()>
              <p role="alert" class="text-xs text-error">
                {move || i18n.error_text(&error.get())}
                <button
                  type="button"
                  class="ml-2 underline"
                  on:click=move |_| {
                    focus_input();
                    retry.update(|n| *n += 1);
                  }
                >
                  {move || i18n.text("ui-retry")}
                </button>
              </p>
            </Show>
            <Show when=move || error.with(String::is_empty) && has_more.get()>
              <button
                type="button"
                class="mt-1 text-xs underline text-accent"
                disabled=busy
                on:click=move |_| {
                  focus_input();
                  page.update(|n| *n += 1);
                }
              >
                {move || i18n.text("ui-load-more")}
              </button>
            </Show>
          </div>
        </AutocompleteSelect>
        <Show when=move || selected_error.with(Option::is_some)>
          <p role="alert" class="mt-1 text-xs text-error">
            {move || {
              selected_error
                .with(|error| match error {
                  Some(SelectedRecordError::Missing) => i18n.text("ui-selected-record-unavailable"),
                  Some(SelectedRecordError::Request(message)) => i18n.error_text(message),
                  None => String::new(),
                })
            }}
            <button
              type="button"
              class="ml-2 underline"
              disabled=move || disabled.get()
              on:click=move |_| selected_retry.update(|n| *n += 1)
            >
              {move || i18n.text("ui-retry")}
            </button>
          </p>
        </Show>
      </div>
    }
}
