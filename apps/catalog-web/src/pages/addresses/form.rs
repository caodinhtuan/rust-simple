//! Customer address create and edit form view.

use crate::pages::crud;
use leptos::prelude::*;

#[component]
pub(crate) fn page(editing: bool) -> impl IntoView {
    view! { <crud::form::Page config=super::config() editing /> }
}
