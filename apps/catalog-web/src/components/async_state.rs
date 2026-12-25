use crate::i18n::I18n;
use leptos::prelude::*;
use lucide_leptos::RotateCw;

/// Shared loading and message feedback for API-backed resource views.
#[component]
pub(crate) fn async_state(
    loading: ReadSignal<bool>,
    message: Signal<String>,
    #[prop(optional)] error: bool,
    #[prop(optional)] on_retry: Option<Callback<()>>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    view! {
      <Show when=move || loading.get()>
        <div
          class=concat!(
            "flex gap-3 items-center py-3 px-3 my-3 text-sm rounded-lg border border-line bg-surface-muted ",
            "text-muted",
          )
          role="status"
          aria-live="polite"
        >
          <span
            class="rounded-full border-2 animate-spin size-4 border-accent/25 border-t-accent"
            aria-hidden="true"
          ></span>
          <span>{move || i18n.text("ui-loading")}</span>
          <span class="flex gap-1 ml-auto" aria-hidden="true">
            <span class="rounded-full animate-bounce size-1.5 bg-accent [animation-delay:-.2s]"></span>
            <span class="rounded-full animate-bounce size-1.5 bg-accent [animation-delay:-.1s]"></span>
            <span class="rounded-full animate-bounce size-1.5 bg-accent"></span>
          </span>
        </div>
      </Show>
      <Show when=move || !message.get().is_empty()>
        <div
          class=concat!(
            "flex flex-wrap gap-3 items-center py-2 px-3 my-3 text-sm rounded-lg border border-line bg-surface-muted ",
            "text-secondary",
          )
          role=if error { "alert" } else { "status" }
          aria-live="polite"
        >
          {move || i18n.error_text(&message.get())}
          {on_retry
            .map(|retry| {
              view! {
                <button
                  type="button"
                  class=concat!(
                    "inline-flex gap-1.5 items-center py-1.5 px-2.5 font-semibold rounded-md border shrink-0 ",
                    "border-line bg-surface text-accent hover:bg-accent-soft",
                  )
                  on:click=move |_| retry.run(())
                >
                  <RotateCw size=14 />
                  {move || i18n.text("ui-retry")}
                </button>
              }
            })}
        </div>
      </Show>
    }
}
