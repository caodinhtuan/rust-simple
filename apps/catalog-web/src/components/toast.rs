use crate::i18n::I18n;
use leptos::prelude::*;
use lucide_leptos::X;
use std::cell::{Cell, RefCell};
use wasm_bindgen::{JsCast, closure::Closure};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ToastKind {
    Success,
    Error,
}

#[derive(Clone, PartialEq, Eq)]
enum ToastBody {
    Localized(&'static str),
    Message(String),
}

#[derive(Clone, PartialEq, Eq)]
struct ToastItem {
    id: u64,
    kind: ToastKind,
    body: ToastBody,
}

thread_local! {
    static TOAST_ITEMS: RefCell<Option<RwSignal<Vec<ToastItem>>>> = const { RefCell::new(None) };
    static NEXT_TOAST_ID: Cell<u64> = const { Cell::new(0) };
}

#[component]
pub(crate) fn toast_viewport() -> impl IntoView {
    let i18n = expect_context::<I18n>();
    let items = RwSignal::new(Vec::<ToastItem>::new());
    TOAST_ITEMS.with(|store| *store.borrow_mut() = Some(items));

    view! {
      <div
        class="flex fixed right-4 top-20 z-50 flex-col gap-2 pointer-events-none w-[min(24rem,calc(100vw-2rem))]"
        aria-live="polite"
        aria-relevant="additions text"
      >
        <For
          each=move || items.get()
          key=|toast| toast.id
          children=move |toast| {
            let (style, icon, role) = match toast.kind {
              ToastKind::Success => ("border-stock-success-border bg-success-bg text-success-text", "✓", "status"),
              ToastKind::Error => ("border-stock-danger-border bg-error-bg text-error", "!", "alert"),
            };
            let body = toast.body.clone();
            view! {
              <div
                class=format!(
                  "pointer-events-auto flex items-start gap-3 rounded-xl border px-4 py-3 shadow-lg {style}",
                )
                role=role
              >
                <span
                  class="grid place-items-center text-xs font-black rounded-full size-5 shrink-0 bg-white/70"
                  aria-hidden="true"
                >
                  {icon}
                </span>
                <p class="flex-1 m-0 min-w-0 text-sm font-medium break-words">
                  {move || match &body {
                    ToastBody::Localized(key) => i18n.text(key),
                    ToastBody::Message(message) => i18n.error_text(message),
                  }}
                </p>
                <button
                  type="button"
                  class=concat!(
                    "grid place-items-center -mt-1 -mr-2 rounded-md cursor-pointer hover:text-current size-7 ",
                    "shrink-0 text-current/70 hover:bg-black/5",
                  )
                  aria-label=move || i18n.text("ui-dismiss-notification")
                  on:click=move |_| dismiss(toast.id)
                >
                  <X size=16 />
                </button>
              </div>
            }
          }
        />
      </div>
    }
}

pub(crate) fn notify_success(message_key: &'static str) {
    push_toast(ToastKind::Success, ToastBody::Localized(message_key));
}

pub(crate) fn notify_error(message: String) {
    if message.contains("NetworkError") || message.contains("Failed to fetch") {
        push_toast(ToastKind::Error, ToastBody::Localized("ui-error-network"));
        return;
    }
    push_toast(ToastKind::Error, ToastBody::Message(message));
}

pub(crate) fn notify_api_error(code: &str, fallback: String) {
    let message_key = match code {
        "insufficient_stock" => Some("ui-error-insufficient-stock"),
        "resource_inactive" => Some("ui-error-resource-inactive"),
        "invalid_order_state" => Some("ui-error-invalid-order-state"),
        "not_found" => Some("ui-error-not-found"),
        "validation_error" => Some("ui-error-validation"),
        "database_busy" => Some("ui-error-database-busy"),
        "internal_error" => Some("ui-error-server"),
        _ => None,
    };
    if let Some(message_key) = message_key {
        notify_error_localized(message_key);
    } else {
        notify_error(fallback);
    }
}

fn notify_error_localized(message_key: &'static str) {
    push_toast(ToastKind::Error, ToastBody::Localized(message_key));
}

fn push_toast(kind: ToastKind, body: ToastBody) {
    let Some(items) = TOAST_ITEMS.with(|store| *store.borrow()) else {
        return;
    };
    let is_duplicate = items.with_untracked(|current| {
        current
            .last()
            .is_some_and(|last| last.kind == kind && last.body == body)
    });
    if is_duplicate {
        return;
    }

    let id = NEXT_TOAST_ID.with(|next| {
        let id = next.get() + 1;
        next.set(id);
        id
    });
    items.update(|current| {
        if current.len() >= 4 {
            current.remove(0);
        }
        current.push(ToastItem { id, kind, body });
    });

    let callback = Closure::once_into_js(move || dismiss(id));
    if let Some(window) = web_sys::window() {
        let callback = callback.unchecked_ref::<js_sys::Function>();
        let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
            callback, 5000,
        );
    }
}

fn dismiss(id: u64) {
    TOAST_ITEMS.with(|store| {
        if let Some(items) = *store.borrow() {
            items.update(|current| current.retain(|toast| toast.id != id));
        }
    });
}
