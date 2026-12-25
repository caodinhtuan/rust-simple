//! Order lifecycle API operations, separate from generic CRUD requests.

use crate::api;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::Value;

/// Apply an order state transition and replace the current read-only detail.
pub(crate) fn transition_order(
    id: String,
    action: &'static str,
    order: RwSignal<Option<Value>>,
    busy: RwSignal<bool>,
    error: RwSignal<String>,
    scope: crate::request_scope::RequestScope,
) {
    let ticket = scope.begin();
    busy.set(true);
    error.set(String::new());
    spawn_local(async move {
        let path = format!("/orders/{id}/{action}");
        let result = api::post::<_, Value>(&path, &serde_json::json!({})).await;
        if !ticket.is_current() {
            return;
        }
        match result {
            Ok(value) => order.set(Some(value)),
            Err(message) => error.set(message),
        }
        busy.set(false);
    });
}
