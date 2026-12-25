//! Order resource pages, split by collection, draft creation, detail, and lifecycle.

mod data;
pub(crate) mod detail;
pub(crate) mod draft;
mod editor;
pub(crate) mod invoice;
mod item_quantity;
pub(crate) mod lifecycle;
pub(crate) mod list;

pub(super) fn card_surface_class(status: &str) -> &'static str {
    match status {
        "confirmed" => "border-order-confirmed-border bg-order-confirmed-bg",
        "cancelled" => "border-order-cancelled-border bg-order-cancelled-bg",
        "insufficient" => "border-stock-danger-border bg-stock-danger-bg",
        "low" => "border-stock-warning-border bg-stock-warning-bg",
        "sufficient" => "border-stock-success-border bg-stock-success-bg",
        _ => "border-line bg-surface",
    }
}

pub(crate) fn status_presentation(
    status: &str,
) -> (&'static str, &'static str, &'static str) {
    match status {
        "draft" => (
            "ui-draft",
            "border-stock-warning-border bg-stock-warning-bg",
            "text-stock-warning-text",
        ),
        "confirmed" => (
            "ui-confirmed",
            "border-order-confirmed-border bg-order-confirmed-bg",
            "text-order-confirmed-text",
        ),
        "cancelled" => (
            "ui-cancelled",
            "border-order-cancelled-border bg-order-cancelled-bg",
            "text-order-cancelled-text",
        ),
        _ => (
            "ui-order-status-unknown",
            "border-line bg-surface-muted",
            "text-secondary",
        ),
    }
}
