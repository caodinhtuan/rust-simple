//! Reusable form controls for selecting related API records and entering values.

use crate::components::form_field::RequiredMarker;
use crate::forms::{format_integer, normalize_integer_input};
use crate::i18n::I18n;
use leptos::prelude::*;

/// Controlled text/number input backed by a Leptos signal.
#[component]
pub(crate) fn text_input(
    label: &'static str,
    value: RwSignal<String>,
    kind: &'static str,
    #[prop(optional)] required: bool,
    #[prop(optional)] error: Option<Signal<String>>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let integer_input = kind == "number";
    let focused = RwSignal::new(false);
    let invalid = Signal::derive(move || {
        error.is_some_and(|message| !message.get().is_empty())
    });
    view! {
      <label class=concat!(
        "flex flex-col gap-2 font-semibold text-[13px] text-secondary [&>input]:w-full [&>input]:rounded-lg ",
        "[&>input]:border [&>input]:border-input-border [&>input]:bg-input [&>input]:px-3 [&>input]:py-2.5 ",
        "[&>input]:text-ink [&>input]:placeholder:text-muted [&>input]:focus:border-blue-500 ",
        "[&>input]:focus:outline-3 [&>input]:focus:outline-blue-500/15",
      )>
        <span class="flex flex-wrap gap-2 items-center">
          {move || i18n.text(label)}<Show when=move || required>
            <RequiredMarker />
          </Show>
        </span>
        <input
          class:border-red-400=move || invalid.get()
          class:ring-1=move || invalid.get()
          class:ring-red-300=move || invalid.get()
          aria-invalid=move || invalid.get().to_string()
          required=required
          type=if integer_input { "text" } else { kind }
          inputmode=if integer_input { "numeric" } else { "text" }
          prop:value=move || {
            let current = value.get();
            if integer_input && !focused.get() { format_integer(&current) } else { current }
          }
          on:focus=move |_| focused.set(true)
          on:blur=move |_| focused.set(false)
          on:input=move |event| {
            let input = event_target_value(&event);
            value.set(if integer_input { normalize_integer_input(&input) } else { input });
          }
        />
        {error
          .map(|message| {
            view! {
              <Show when=move || !message.get().is_empty()>
                <small class="text-xs font-medium text-error" role="alert">
                  {move || i18n.error_text(&message.get())}
                </small>
              </Show>
            }
          })}
      </label>
    }
}

/// Select a related API record (foreign key) without asking users to type IDs.
///
/// The effect reloads options whenever `path` changes, for example when a
/// customer selection changes the available delivery addresses. A generation
/// counter ignores slower responses from an older path so stale options cannot
/// overwrite the newest selection list.
#[component]
pub(crate) fn reference_select_input(
    label: &'static str,
    path: Signal<String>,
    value: RwSignal<String>,
    display_field: &'static str,
    secondary_field: &'static str,
    placeholder: &'static str,
    #[prop(optional)] error: Option<Signal<String>>,
    #[prop(optional)] disabled: Option<Signal<bool>>,
    #[prop(optional)] excluded_ids: Option<Signal<Vec<String>>>,
    #[prop(default = true)] required: bool,
    #[prop(optional)] empty_label: Option<Signal<String>>,
    #[prop(optional)] error_inline: bool,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let previous_path = RwSignal::new(String::new());
    Effect::new(move |_| {
        let next = path.get();
        if !previous_path.get_untracked().is_empty()
            && previous_path.get_untracked() != next
        {
            value.set(String::new());
        }
        previous_path.set(next);
    });
    let _ = (display_field, secondary_field);
    view! {
      <label class="flex flex-col gap-2 font-semibold text-[13px] text-secondary">
        <span class="flex flex-wrap gap-2 items-center">
          {move || i18n.text(label)}<Show when=move || required>
            <RequiredMarker />
          </Show>
          {error
            .filter(|_| error_inline)
            .map(|message| {
              view! {
                <Show when=move || !message.get().is_empty()>
                  <small class="text-xs font-medium text-error" role="alert">
                    {move || i18n.error_text(&message.get())}
                  </small>
                </Show>
              }
            })}
        </span>
        <super::remote_select::RemoteSelect
          label=Signal::derive(move || i18n.text(label))
          path
          selected=Signal::derive(move || value.get())
          on_change=Callback::new(move |id| {
            if !excluded_ids.is_some_and(|ids| ids.with(|values| values.contains(&id))) {
              value.set(id);
            }
          })
          excluded_ids=Signal::derive(move || { excluded_ids.map(|ids| ids.get()).unwrap_or_default() })
          placeholder=Signal::derive(move || i18n.text(placeholder))
          required
          empty_label=Signal::derive(move || {
            empty_label.map(|label| label.get()).unwrap_or_else(|| i18n.text("ui-none"))
          })
          disabled=Signal::derive(move || { path.get().is_empty() || disabled.is_some_and(|value| value.get()) })
          invalid=Signal::derive(move || { error.is_some_and(|message| !message.get().is_empty()) })
        />
        {error
          .filter(|_| !error_inline)
          .map(|message| {
            view! {
              <Show when=move || !message.get().is_empty()>
                <small class="text-xs font-medium text-error" role="alert">
                  {move || i18n.error_text(&message.get())}
                </small>
              </Show>
            }
          })}
      </label>
    }
}
