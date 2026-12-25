//! URL-driven order loading; bounded server pagination with no client hydration scans.
use crate::{
    api,
    models::{OrderSummary, Page},
    request_scope::RequestScope,
};
use leptos::{prelude::*, task::spawn_local};
#[derive(Clone, Copy)]
pub(super) struct OrderListState {
    pub orders: RwSignal<Vec<OrderSummary>>,
    pub total: RwSignal<i64>,
    pub busy: RwSignal<bool>,
    pub error: RwSignal<String>,
    pub scope: StoredValue<RequestScope>,
}
pub(super) fn load_orders(query: String, state: OrderListState) {
    let ticket = state.scope.get_value().begin();
    state.busy.set(true);
    state.error.set(String::new());
    spawn_local(async move {
        let response = api::get_for_scope::<Page<OrderSummary>>(
            &format!("/orders?{query}"),
            &ticket,
        )
        .await;
        if !ticket.is_current() {
            return;
        }
        match response {
            Ok(page) => {
                debug_assert!(
                    page.pagination.page > 0 && page.pagination.per_page > 0
                );
                state.orders.set(page.data);
                state.total.set(page.pagination.total);
            }
            Err(message) => state.error.set(message),
        }
        state.busy.set(false);
    });
}
