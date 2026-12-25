//! Result and status types rendered by the performance page.

#[derive(Clone, Debug)]
pub(super) struct RouteResult {
    pub(super) label: &'static str,
    pub(super) path: &'static str,
    pub(super) successful_requests: usize,
    pub(super) median_ms: Option<f64>,
    pub(super) minimum_ms: Option<f64>,
    pub(super) maximum_ms: Option<f64>,
    pub(super) response_bytes: usize,
    pub(super) error: Option<String>,
}

#[derive(Clone, Copy)]
pub(super) enum RouteHealth {
    Ok,
    Slow,
    Failed,
}
