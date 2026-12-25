//! Stock adjustment form for inventory ledger writes.

use crate::components::form_controls::TextInput;
use leptos::prelude::*;
use lucide_leptos::ArrowLeftRight;

#[component]
pub(crate) fn form(
    warehouse_id: ReadSignal<String>,
    product_id: ReadSignal<String>,
    revision: ReadSignal<u64>,
    delta: RwSignal<String>,
    idempotency_key: RwSignal<String>,
    field_errors: RwSignal<std::collections::HashMap<String, String>>,
    busy: ReadSignal<bool>,
    on_submit: Callback<web_sys::SubmitEvent>,
) -> impl IntoView {
    let i18n = expect_context::<crate::i18n::I18n>();
    view! {
      <form
        class="grid grid-cols-2 gap-4 p-5 mt-6 rounded-xl bg-surface-muted max-[760px]:grid-cols-1"
        novalidate
        on:submit=move |event| on_submit.run(event)
      >
        <h2 class="col-span-full text-base font-bold text-ink max-[760px]:col-auto">
          {move || i18n.text("ui-adjust-stock")}
        </h2>
        <p class="col-span-full -mt-3 text-xs text-muted max-[760px]:col-auto">
          {move || i18n.text("ui-adjust-stock-help")}
        </p>
        <TextInput
          label="ui-delta"
          value=delta
          kind="number"
          required=true
          error=Signal::derive(move || { field_errors.get().get("delta").cloned().unwrap_or_default() })
        />
        <TextInput
          label="ui-idempotency-key"
          value=idempotency_key
          kind="text"
          required=true
          error=Signal::derive(move || { field_errors.get().get("idempotency_key").cloned().unwrap_or_default() })
        />
        <super::preview::StockPreview warehouse_id product_id delta revision />
        <button
          class=concat!(
            "inline-flex gap-2 items-center py-2 px-3 text-sm font-semibold text-white rounded-lg border ",
            "disabled:cursor-wait border-catalog-500 bg-catalog-500 hover:bg-catalog-600 disabled:opacity-55",
          )
          type="submit"
          disabled=busy
        >
          <ArrowLeftRight size=16 />
          {move || i18n.text("ui-submit-adjustment")}
        </button>
      </form>
    }
}
