use crate::i18n::I18n;
use leptos::prelude::*;

/// Labeled field wrapper used by resource-specific form controls.
#[component]
pub(crate) fn form_field(
    label: Signal<String>,
    required: bool,
    #[prop(optional)] hint: Option<String>,
    #[prop(optional)] error: Option<Signal<String>>,
    children: Children,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    view! {
      <label class="flex flex-col gap-2 font-semibold text-[13px] text-secondary">
        <span class="flex flex-wrap gap-2 items-center">
          {move || label.get()} <Show when=move || required>
            <RequiredMarker />
          </Show>
        </span>
        {children()}
        {hint
          .map(|hint| {
            view! { <small class="font-medium text-[11px] text-muted">{hint}</small> }
          })}
        {error
          .map(|error| {
            view! {
              <Show when=move || !error.get().is_empty()>
                <small class="text-xs font-medium text-error" role="alert">
                  {move || i18n.error_text(&error.get())}
                </small>
              </Show>
            }
          })}
      </label>
    }
}

#[component]
pub(crate) fn required_marker() -> impl IntoView {
    let i18n = expect_context::<I18n>();
    view! {
      <span class=concat!(
        "inline-flex gap-1 items-center py-1 px-2 font-bold leading-none rounded-full border ",
        "border-stock-warning-border bg-stock-warning-bg text-[10px] text-stock-warning-text",
      )>
        <span class="text-red-600" aria-hidden="true">
          "*"
        </span>
        {move || i18n.text("ui-required-label")}
      </span>
    }
}
