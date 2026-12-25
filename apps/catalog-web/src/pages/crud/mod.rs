//! Shared CRUD engine; resource modules supply their own configuration.

pub(crate) mod data;
pub(crate) mod detail;
pub(crate) mod form;
pub(crate) mod helpers;
pub(crate) mod list;
pub(crate) mod routes;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    List,
    Detail,
    Create,
    Edit,
}

/// Keep resource modules and routes explicit while sharing their page wiring.
macro_rules! resource_page {
    ($resource:literal) => {
        pub(crate) mod detail;
        pub(crate) mod form;
        pub(crate) mod list;

        #[leptos::component]
        pub(crate) fn page(
            screen: crate::pages::crud::Screen,
        ) -> impl leptos::IntoView {
            use crate::pages::crud::Screen;
            use leptos::prelude::*;
            match screen {
                Screen::List => view! { <list::Page /> }.into_any(),
                Screen::Detail => view! { <detail::Page /> }.into_any(),
                Screen::Create => {
                    view! { <form::Page editing=false /> }.into_any()
                }
                Screen::Edit => {
                    view! { <form::Page editing=true /> }.into_any()
                }
            }
        }

        pub(super) fn config() -> crate::forms::EntityConfig {
            crate::forms::config($resource)
        }
    };
}
pub(crate) use resource_page;
