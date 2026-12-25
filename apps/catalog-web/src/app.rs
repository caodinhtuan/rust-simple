//! Root application module; the shell and route outlet live in `layout`.

mod connection;
mod header;
mod home;
mod layout;
mod overview_charts;
mod router;
mod sidebar;

pub(crate) use layout::App;

mod api_versions;
