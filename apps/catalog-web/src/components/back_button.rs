use crate::i18n::I18n;
use leptos::prelude::*;
use lucide_leptos::ArrowLeft;

/// Consistent return-to-list action used by detail and creation screens.
#[component]
pub(crate) fn back_button(on_click: Callback<()>) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    view! {
      <button
        type="button"
        class=concat!(
          "inline-flex gap-2 items-center py-2.5 px-3.5 text-sm font-semibold rounded-xl border shadow-sm transition ",
          "duration-200 cursor-pointer hover:shadow hover:-translate-x-0.5 group border-line bg-surface ",
          "text-secondary hover:border-accent/40 hover:bg-accent-soft hover:text-accent focus-visible:outline-2 ",
          "focus-visible:outline-offset-2 focus-visible:outline-accent",
        )
        on:click=move |_| on_click.run(())
      >
        <span class="inline-flex transition-transform duration-200 group-hover:-translate-x-0.5" aria-hidden="true">
          <ArrowLeft size=17 />
        </span>
        <span>{move || i18n.text("ui-back-to-list")}</span>
      </button>
    }
}
