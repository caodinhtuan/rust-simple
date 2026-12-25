use crate::components::autocomplete_select::AutocompleteSelect;
use crate::formatting::DisplayFormat;
use crate::i18n::I18n;
use leptos::prelude::*;
use lucide_leptos::{ChevronLeft, ChevronRight};

pub(crate) const PAGE_SIZE_OPTIONS: [u32; 5] = [10, 20, 50, 100, 150];

/// Server-backed page controls; callers own the URL and data refresh behavior.
#[component]
pub(crate) fn pagination(
    page: ReadSignal<u32>,
    page_size: ReadSignal<u32>,
    total: ReadSignal<i64>,
    visible_count: Signal<usize>,
    busy: ReadSignal<bool>,
    on_page: Callback<u32>,
    on_page_size: Callback<u32>,
    #[prop(optional)] options: Option<Vec<u32>>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let page_size_options = Signal::derive(move || {
        options
            .clone()
            .unwrap_or_else(|| PAGE_SIZE_OPTIONS.to_vec())
            .into_iter()
            .map(|size| (size.to_string(), size.to_string()))
            .collect()
    });
    let selected_page_size =
        Signal::derive(move || page_size.get().to_string());
    let page_size_placeholder =
        Signal::derive(move || i18n.text("ui-items-per-page"));
    let page_size_disabled = Signal::derive(move || busy.get());
    let on_page_size_select = Callback::new(move |value: String| {
        if let Ok(size) = value.parse::<u32>() {
            on_page_size.run(size);
        }
    });
    let last_page = move || {
        let size = page_size.get().max(1);
        (total.get().max(0) as u64)
            .div_ceil(u64::from(size))
            .max(1)
            .min(u64::from(u32::MAX)) as u32
    };
    let previous_disabled = move || busy.get() || page.get() <= 1;
    let next_disabled = move || {
        let current_page = page.get();
        busy.get() || current_page >= last_page()
    };
    view! {
      <nav
        class="flex flex-wrap gap-2 justify-end items-center text-xs shrink-0 border-line-soft text-muted"
        aria-label=move || i18n.text("ui-pagination-label")
      >
        <span
          class="mr-auto tabular-nums max-[760px]:w-full"
          aria-live="polite"
          aria-busy=move || busy.get().to_string()
        >
          {move || {
            let locale = i18n.locale();
            let display = DisplayFormat::new(&locale);
            i18n
              .text_with_count(
                &locale,
                "ui-pagination-records",
                visible_count.get() as i64,
                &[
                  ("visible", display.integer(visible_count.get() as i64)),
                  ("total", display.integer(total.get().max(0))),
                ],
              )
          }}
        </span>
        <label class="flex gap-2 items-center">
          <span>{move || i18n.text("ui-items-per-page")}</span>
          <span class="w-24">
            <AutocompleteSelect
              label=Signal::derive(move || i18n.text("ui-items-per-page"))
              options=page_size_options
              selected=selected_page_size
              on_change=on_page_size_select
              placeholder=page_size_placeholder
              required=false
              disabled=page_size_disabled
              open_upward=true
            />
          </span>
        </label>
        <span>
          {move || {
            i18n
              .text_with_args("ui-page-count", &[("page", page.get().to_string()), ("pages", last_page().to_string())])
          }}
        </span>
        <button
          type="button"
          class=concat!(
            "inline-flex gap-2 items-center py-2 px-3 text-sm font-semibold rounded-lg border disabled:opacity-50 ",
            "disabled:cursor-not-allowed border-line bg-surface text-ink hover:bg-surface-muted",
          )
          disabled=previous_disabled
          on:click=move |_| on_page.run(page.get().saturating_sub(1).max(1))
        >
          <ChevronLeft size=16 />
          {move || i18n.text("ui-previous")}
        </button>
        <button
          type="button"
          class=concat!(
            "inline-flex gap-2 items-center py-2 px-3 text-sm font-semibold rounded-lg border disabled:opacity-50 ",
            "disabled:cursor-not-allowed border-line bg-surface text-ink hover:bg-surface-muted",
          )
          disabled=next_disabled
          on:click=move |_| on_page.run(page.get().saturating_add(1))
        >
          {move || i18n.text("ui-next")}
          <ChevronRight size=16 />
        </button>
      </nav>
    }
}
