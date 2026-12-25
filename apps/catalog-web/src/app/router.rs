//! Browser route table and not-found page for Catalog Web.

use crate::i18n::I18n;
use crate::pages;
use leptos::prelude::*;
use leptos_router::components::{Route, Routes};
use leptos_router::{
    hooks::{use_location, use_navigate},
    path,
};

/// Keep the browser tab title synchronized with the active route and locale.
#[component]
pub(crate) fn document_metadata() -> impl IntoView {
    let location = use_location();
    let pathname = location.pathname;
    let i18n = expect_context::<I18n>();

    Effect::new(move |_| {
        let path = pathname.get();
        let title = page_title(&path, i18n);
        if let Some(document) =
            web_sys::window().and_then(|window| window.document())
        {
            document.set_title(&i18n.text_with_args(
                "ui-document-title",
                &[("title", title), ("app", i18n.text("ui-app-name"))],
            ));
            if let Ok(Some(icon)) = document.query_selector("link[rel='icon']")
            {
                let _ = icon.set_attribute("href", "/favicon.svg");
            }
        }
    });

    view! { <span class="hidden" aria-hidden="true"></span> }
}

fn page_title(path: &str, i18n: I18n) -> String {
    let parts = path.trim_matches('/').split('/').collect::<Vec<_>>();
    if let ["orders", id, "invoice"] = parts.as_slice()
        && crate::forms::positive_id(id)
    {
        return i18n.text_with_args(
            "ui-resource-number",
            &[
                ("resource", i18n.text("ui-invoice-title")),
                ("id", (*id).to_owned()),
            ],
        );
    }
    let (resource_key, resource_part) = if parts.contains(&"addresses") {
        (
            "ui-addresses",
            parts.iter().position(|part| *part == "addresses"),
        )
    } else {
        let key = match parts.first().copied().unwrap_or_default() {
            "" => return i18n.text("ui-overview"),
            "source" => return i18n.text("ui-source-title"),
            "performance" => return i18n.text("ui-performance-title"),
            "inventory" => return i18n.text("ui-inventory"),
            "categories" => "ui-categories",
            "products" => "ui-products",
            "brands" => "ui-brands",
            "tags" => "ui-tags",
            "customers" => "ui-customers",
            "warehouses" => "ui-warehouses",
            "orders" => "ui-orders",
            _ => return i18n.text("ui-page-not-found"),
        };
        (key, Some(0))
    };

    let resource = i18n.text(resource_key);
    let resource_index = resource_part.unwrap_or_default();
    if parts.last() == Some(&"new") {
        let action = if parts.first() == Some(&"orders") {
            i18n.text("ui-create-draft-order")
        } else {
            i18n.text("ui-create-record")
        };
        return i18n.text_with_args(
            "ui-action-resource",
            &[("action", action), ("resource", resource)],
        );
    }
    if parts.contains(&"edit") {
        let identifier =
            parts.get(resource_index + 1).copied().unwrap_or_default();
        if !crate::forms::positive_id(identifier) {
            return resource;
        }
        return i18n.text_with_args(
            "ui-edit-resource-number",
            &[("resource", resource), ("id", identifier.to_owned())],
        );
    }
    if parts.len() > resource_index + 1 {
        let identifier = parts[resource_index + 1];
        if crate::forms::positive_id(identifier) {
            return i18n.text_with_args(
                "ui-resource-number",
                &[("resource", resource), ("id", identifier.to_owned())],
            );
        }
    }
    resource
}

/// Render all URL routes inside the router context created by the app shell.
#[component]
pub(crate) fn route_outlet() -> impl IntoView {
    // Omit lab children entirely in admin builds. A unit-valued router child
    // compiles but makes subsequent commerce routes resolve to the fallback.
    macro_rules! routes {
        ($($lab:tt)*) => { view! {
        <Routes fallback=|| view! { <NotFoundPage/> }>
            <Route path=path!("/") view=HomeRoute/>
            $($lab)*
            <Route
                path=path!("/categories")
                view=move || view! { <pages::categories::Page screen=pages::crud::Screen::List/> }
            />
            <Route
                path=path!("/categories/new")
                view=move || view! { <pages::categories::Page screen=pages::crud::Screen::Create/> }
            />
            <Route
                path=path!("/categories/:id/edit")
                view=move || view! { <pages::categories::Page screen=pages::crud::Screen::Edit/> }
            />
            <Route
                path=path!("/categories/:id")
                view=move || view! { <pages::categories::Page screen=pages::crud::Screen::Detail/> }
            />
            <Route
                path=path!("/products")
                view=move || view! { <pages::products::Page screen=pages::crud::Screen::List/> }
            />
            <Route
                path=path!("/products/new")
                view=move || view! { <pages::products::Page screen=pages::crud::Screen::Create/> }
            />
            <Route
                path=path!("/products/:id/edit")
                view=move || view! { <pages::products::Page screen=pages::crud::Screen::Edit/> }
            />
            <Route
                path=path!("/products/:id")
                view=move || view! { <pages::products::Page screen=pages::crud::Screen::Detail/> }
            />
            <Route
                path=path!("/brands")
                view=move || view! { <pages::brands::Page screen=pages::crud::Screen::List/> }
            />
            <Route
                path=path!("/brands/new")
                view=move || view! { <pages::brands::Page screen=pages::crud::Screen::Create/> }
            />
            <Route
                path=path!("/brands/:id/edit")
                view=move || view! { <pages::brands::Page screen=pages::crud::Screen::Edit/> }
            />
            <Route
                path=path!("/brands/:id")
                view=move || view! { <pages::brands::Page screen=pages::crud::Screen::Detail/> }
            />
            <Route
                path=path!("/tags")
                view=move || view! { <pages::tags::Page screen=pages::crud::Screen::List/> }
            />
            <Route
                path=path!("/tags/new")
                view=move || view! { <pages::tags::Page screen=pages::crud::Screen::Create/> }
            />
            <Route
                path=path!("/tags/:id/edit")
                view=move || view! { <pages::tags::Page screen=pages::crud::Screen::Edit/> }
            />
            <Route
                path=path!("/tags/:id")
                view=move || view! { <pages::tags::Page screen=pages::crud::Screen::Detail/> }
            />
            <Route
                path=path!("/customers")
                view=move || view! { <pages::customers::Page screen=pages::crud::Screen::List/> }
            />
            <Route
                path=path!("/customers/new")
                view=move || view! { <pages::customers::Page screen=pages::crud::Screen::Create/> }
            />
            <Route
                path=path!("/customers/:id/edit")
                view=move || view! { <pages::customers::Page screen=pages::crud::Screen::Edit/> }
            />
            <Route
                path=path!("/customers/:id")
                view=move || view! { <pages::customers::Page screen=pages::crud::Screen::Detail/> }
            />
            <Route
                path=path!("/customers/:customer_id/addresses")
                view=move || view! { <pages::addresses::Page screen=pages::crud::Screen::List/> }
            />
            <Route
                path=path!("/customers/:customer_id/addresses/new")
                view=move || view! { <pages::addresses::Page screen=pages::crud::Screen::Create/> }
            />
            <Route
                path=path!("/customers/:customer_id/addresses/:id/edit")
                view=move || view! { <pages::addresses::Page screen=pages::crud::Screen::Edit/> }
            />
            <Route
                path=path!("/customers/:customer_id/addresses/:id")
                view=move || view! { <pages::addresses::Page screen=pages::crud::Screen::Detail/> }
            />
            <Route
                path=path!("/warehouses")
                view=move || view! { <pages::warehouses::Page screen=pages::crud::Screen::List/> }
            />
            <Route
                path=path!("/warehouses/new")
                view=move || view! { <pages::warehouses::Page screen=pages::crud::Screen::Create/> }
            />
            <Route
                path=path!("/warehouses/:id/edit")
                view=move || view! { <pages::warehouses::Page screen=pages::crud::Screen::Edit/> }
            />
            <Route
                path=path!("/warehouses/:id")
                view=move || view! { <pages::warehouses::Page screen=pages::crud::Screen::Detail/> }
            />
            <Route path=path!("/orders/new") view=pages::orders::draft::Page/>
            <Route path=path!("/orders/:id/invoice") view=pages::orders::invoice::Page/>
            <Route path=path!("/orders/:id") view=pages::orders::detail::Page/>
            <Route path=path!("/orders") view=pages::orders::list::Page/>
            <Route path=path!("/inventory") view=pages::inventory::Page/>
        </Routes>
        } };
    }
    #[cfg(feature = "lab")]
    {
        routes!(<LabRoutes/>)
    }
    #[cfg(not(feature = "lab"))]
    {
        routes!()
    }
}

// Route definitions are transparent router children, rather than renderable views.
#[cfg(feature = "lab")]
#[component(transparent)]
fn lab_routes() -> impl leptos_router::MatchNestedRoutes + Clone + Send {
    (
        Route(
            leptos_router::components::RouteProps::builder()
                .path(path!("/source"))
                .view(pages::source::Page)
                .build(),
        ),
        Route(
            leptos_router::components::RouteProps::builder()
                .path(path!("/source/file"))
                .view(pages::source::FullFilePage)
                .build(),
        ),
        Route(
            leptos_router::components::RouteProps::builder()
                .path(path!("/performance"))
                .view(pages::performance::Page)
                .build(),
        ),
    )
}

#[component]
fn not_found_page() -> impl IntoView {
    view! {
      <crate::components::error_page::ErrorPage
        status=404
        title_key="ui-page-not-found"
        description_key="ui-page-not-found-description"
        action_key="ui-error-go-home"
      />
    }
}

#[component]
fn home_route() -> impl IntoView {
    let navigate = use_navigate();
    view! {
      <super::home::HomePage on_navigate=Callback::new(move |key: &'static str| {
        navigate(&format!("/{key}"), Default::default());
      }) />
    }
}
