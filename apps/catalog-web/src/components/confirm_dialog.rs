use crate::components::button_styles::{
    BUTTON_DANGER, BUTTON_PRIMARY, BUTTON_SECONDARY,
};
use crate::i18n::I18n;
use leptos::prelude::*;
use lucide_leptos::{Check, Trash, X};

/// Accessible confirmation dialog; the owning page performs the confirmed action.
#[component]
pub(crate) fn confirm_dialog(
    open: ReadSignal<bool>,
    busy: ReadSignal<bool>,
    title: Signal<String>,
    message: Signal<String>,
    confirm_label: Signal<String>,
    destructive: Signal<bool>,
    error: Signal<String>,
    on_cancel: Callback<()>,
    on_confirm: Callback<()>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let section = NodeRef::<leptos::html::Section>::new();
    super::dialog_focus::use_focus(open, section);
    view! {
      <Show when=move || open.get()>
        <div class="grid fixed inset-0 z-50 place-items-center p-4 bg-slate-950/55" on:click=move |_| on_cancel.run(())>
          <section
            node_ref=section
            class="p-6 w-full max-w-md rounded-2xl border shadow-2xl border-line bg-surface"
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="confirm-dialog-title"
            aria-describedby="confirm-dialog-description"
            tabindex="-1"
            on:click=|event| event.stop_propagation()
            on:keydown=move |event: web_sys::KeyboardEvent| {
              super::dialog_focus::trap(&event);
              if event.key() == "Escape" && !busy.get() {
                on_cancel.run(());
              }
            }
          >
            <h2 id="confirm-dialog-title" class="mb-2 text-lg font-bold text-ink">
              {move || title.get()}
            </h2>
            <p id="confirm-dialog-description" class="text-sm leading-relaxed text-secondary">
              {move || i18n.error_text(&message.get())}
            </p>
            <Show when=move || !error.get().is_empty()>
              <p
                class="py-2 px-3 mt-3 text-sm rounded-lg border border-stock-danger-border bg-error-bg text-error"
                role="alert"
              >
                {move || i18n.error_text(&error.get())}
              </p>
            </Show>
            <div class="flex gap-2 justify-end mt-6">
              <button
                type="button"
                class=BUTTON_SECONDARY
                data-dialog-initial-focus
                disabled=busy
                on:click=move |_| on_cancel.run(())
              >
                <X size=16 />
                {move || i18n.text("ui-cancel")}
              </button>
              <button
                type="button"
                class=move || { if destructive.get() { BUTTON_DANGER } else { BUTTON_PRIMARY } }
                disabled=busy
                on:click=move |_| on_confirm.run(())
              >
                {move || {
                  if destructive.get() {
                    view! { <Trash size=16 /> }.into_any()
                  } else {
                    view! { <Check size=16 /> }.into_any()
                  }
                }}
                {move || { if busy.get() { i18n.text("ui-loading") } else { confirm_label.get() } }}
              </button>
            </div>
          </section>
        </div>
      </Show>
    }
}
