use crate::components::autocomplete_select::AutocompleteSelect;
use crate::i18n::I18n;
use leptos::prelude::*;
use lucide_leptos::Search;

#[component]
fn apply_filters_button(
    busy: RwSignal<bool>,
    on_apply: Callback<()>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    view! {
      <button
        type="button"
        class=concat!(
          "inline-flex gap-2 justify-center items-center py-2 px-3 h-11 text-sm font-semibold text-white ",
          "whitespace-nowrap rounded-lg border disabled:cursor-wait shrink-0 border-catalog-500 bg-catalog-500 ",
          "hover:bg-catalog-600 disabled:opacity-55",
        )
        disabled=busy
        on:click=move |_| on_apply.run(())
      >
        <Search size=16 />
        {move || i18n.text("ui-apply-filters")}
      </button>
    }
}

#[component]
fn search_filter_input(
    search: RwSignal<String>,
    label: &'static str,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    view! {
      <label class="flex flex-col gap-2 min-w-0 font-semibold text-[13px] text-secondary">
        <span>{move || i18n.text(label)}</span>
        <input
          class="py-2.5 px-3 w-full min-w-0 h-11 text-sm rounded-lg border border-input-border bg-input text-ink"
          type="search"
          prop:value=move || search.get()
          on:input=move |event| search.set(event_target_value(&event))
        />
      </label>
    }
}

#[component]
fn status_filter_input(
    status: RwSignal<String>,
    busy: RwSignal<bool>,
    options: Signal<Vec<(String, String)>>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    view! {
      <label class="flex flex-col gap-2 min-w-0 font-semibold text-[13px] text-secondary">
        <span>{move || i18n.text("ui-status-filter")}</span>
        <AutocompleteSelect
          label=Signal::derive(move || i18n.text("ui-status-filter"))
          options=options
          selected=Signal::derive(move || status.get())
          on_change=Callback::new(move |value| status.set(value))
          placeholder=Signal::derive(move || i18n.text("ui-all-statuses"))
          required=false
          disabled=busy.read_only().into()
        />
      </label>
    }
}

fn status_options(i18n: I18n) -> Signal<Vec<(String, String)>> {
    Signal::derive(move || {
        vec![
            (String::new(), i18n.text("ui-all-statuses")),
            ("active".to_owned(), i18n.text("ui-active")),
            ("inactive".to_owned(), i18n.text("ui-inactive")),
        ]
    })
}

/// Product list filters; applying them is delegated to the page/router.
#[component]
pub(crate) fn filter_toolbar(
    search: RwSignal<String>,
    category: RwSignal<String>,
    status: RwSignal<String>,
    busy: RwSignal<bool>,
    on_apply: Callback<()>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let options = status_options(i18n);
    view! {
      <div
        class=concat!(
          "grid grid-cols-1 gap-3 items-end p-4 mb-5 rounded-xl border border-line bg-surface-muted ",
          "min-[761px]:grid-cols-2 min-[1100px]:grid-cols-[minmax(0,2fr)_minmax(0,1fr)_minmax(0,1fr)_auto]",
        )
        role="search"
        aria-label=move || i18n.text("ui-product-filters")
      >
        <SearchFilterInput search=search label="ui-search-name-sku" />
        <label class="flex flex-col gap-2 min-w-0 font-semibold text-[13px] text-secondary">
          <span>{move || i18n.text("ui-category-filter")}</span>
          <crate::components::remote_select::RemoteSelect
            label=Signal::derive(move || i18n.text("ui-category-filter"))
            path=Signal::derive(|| "/categories".to_owned())
            selected=Signal::derive(move || category.get())
            on_change=Callback::new(move |value| category.set(value))
            placeholder=Signal::derive(move || i18n.text("ui-all-categories"))
            empty_label=Signal::derive(move || i18n.text("ui-all-categories"))
            required=false
            disabled=busy.read_only().into()
          />
        </label>
        <StatusFilterInput status=status busy=busy options=options />
        <ApplyFiltersButton busy=busy on_apply=on_apply />
      </div>
    }
}

/// Search fields for standard entity lists, with optional active status filter.
#[component]
pub(crate) fn entity_filter_toolbar(
    search: RwSignal<String>,
    status: RwSignal<String>,
    busy: RwSignal<bool>,
    on_apply: Callback<()>,
    search_label: &'static str,
    show_status: bool,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let options = status_options(i18n);
    view! {
      <div
        class=move || {
          if show_status {
            "mb-4 grid grid-cols-1 items-end gap-3 rounded-xl border border-line bg-surface-muted \
            p-4 min-[761px]:grid-cols-[minmax(0,1fr)_minmax(0,1fr)_auto]"
          } else {
            "mb-4 grid grid-cols-1 items-end gap-3 rounded-xl border border-line bg-surface-muted \
            p-4 min-[761px]:grid-cols-[minmax(0,1fr)_auto]"
          }
        }
        role="search"
        aria-label=move || i18n.text("ui-entity-filters")
      >
        <SearchFilterInput search=search label=search_label />
        <Show when=move || show_status>
          <StatusFilterInput status=status busy=busy options=options />
        </Show>
        <ApplyFiltersButton busy=busy on_apply=on_apply />
      </div>
    }
}
