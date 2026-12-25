//! Product collection with server-side search and filters.

use crate::pages::crud;
use leptos::prelude::*;

#[component]
pub(crate) fn page() -> impl IntoView {
    view! { <crud::list::Page config=super::config() /> }
}
