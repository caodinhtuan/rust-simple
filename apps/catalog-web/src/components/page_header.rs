use crate::i18n::I18n;
use leptos::prelude::*;

/// Consistent title area for resource pages, with an optional primary action.
#[component]
pub(crate) fn page_header(
    title: Signal<String>,
    description: Signal<String>,
    action: AnyView,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    view! {
      <header class="flex flex-wrap gap-4 justify-between items-end pb-5 mb-4 border-b border-line-soft">
        <div>
          <p class="mb-1 font-extrabold text-blue-500 uppercase text-[11px] tracking-[.14em]">
            {move || i18n.text("ui-page-eyebrow")}
          </p>
          <h1 class="mb-1 text-2xl font-bold tracking-tight text-ink">{move || title.get()}</h1>
          <p class="m-0 text-sm text-muted">{move || description.get()}</p>
        </div>
        <div class="min-w-0 max-w-full shrink-0">{action}</div>
      </header>
    }
}
