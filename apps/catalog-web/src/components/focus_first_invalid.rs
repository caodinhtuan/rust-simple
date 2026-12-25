//! Focus the first invalid control after a form validation attempt.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

#[component]
pub(crate) fn focus_first_invalid(
    container_id: &'static str,
    request: ReadSignal<u64>,
) -> impl IntoView {
    let previous_request = StoredValue::new(request.get_untracked());
    Effect::new(move |_| {
        let current_request = request.get();
        if current_request == previous_request.get_value() {
            return;
        }
        previous_request.set_value(current_request);
        set_timeout(
            move || {
                let Some(control) = web_sys::window()
                    .and_then(|window| window.document())
                    .and_then(|document| {
                        document
                            .get_element_by_id(container_id)?
                            .query_selector("[aria-invalid=\"true\"]")
                            .ok()
                            .flatten()
                    })
                else {
                    return;
                };
                if let Ok(control) = control.dyn_into::<web_sys::HtmlElement>()
                {
                    let _ = control.focus();
                }
            },
            std::time::Duration::ZERO,
        );
    });
    ().into_view()
}
