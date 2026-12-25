//! Read-only warehouse detail view.

use crate::pages::crud;
use leptos::prelude::*;

#[component]
pub(crate) fn page() -> impl IntoView {
    view! { <crud::detail::Page config=super::config() /> }
}
