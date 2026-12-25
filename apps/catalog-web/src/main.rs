//! Browser entry point for the Catalog administration UI.
//!
//! Browser-only modules compile for WASM. The native `main` stays empty so
//! pure form-conversion tests can run on the host without a browser runtime.

#[cfg(target_arch = "wasm32")]
mod api;
#[cfg(any(target_arch = "wasm32", test))]
mod api_url;
#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(target_arch = "wasm32")]
mod components;
#[cfg(test)]
#[path = "pages/crud/routes.rs"]
mod crud_routes_for_tests;
#[cfg(any(target_arch = "wasm32", test))]
mod formatting;
#[cfg(any(target_arch = "wasm32", test))]
mod forms;
#[cfg(any(target_arch = "wasm32", test))]
mod i18n;
#[cfg(target_arch = "wasm32")]
mod models;
#[cfg(target_arch = "wasm32")]
mod pages;
#[cfg(any(target_arch = "wasm32", test))]
mod request_scope;
#[cfg(target_arch = "wasm32")]
mod row_index;

#[cfg(target_arch = "wasm32")]
fn main() {
    use leptos::mount::mount_to_body;

    // Attach the root Leptos component to the page's `<body>` element.
    mount_to_body(app::App);
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
