//! API routes and fixed parameters for the browser benchmark.

#[derive(Clone, Copy)]
pub(super) struct BenchmarkRoute {
    pub(super) label: &'static str,
    pub(super) path: &'static str,
}

pub(super) const WARMUP_REQUESTS: usize = 1;
pub(super) const MEASURED_REQUESTS: usize = 100;
pub(super) const SLOW_THRESHOLD_MS: f64 = 500.0;

pub(super) const ROUTES: [BenchmarkRoute; 9] = [
    BenchmarkRoute { label: "ui-performance-health", path: "/health" },
    BenchmarkRoute {
        label: "ui-performance-categories",
        path: "/categories?page=1&per_page=20",
    },
    BenchmarkRoute {
        label: "ui-performance-products",
        path: "/products?page=1&per_page=20",
    },
    BenchmarkRoute {
        label: "ui-performance-brands",
        path: "/brands?page=1&per_page=20",
    },
    BenchmarkRoute {
        label: "ui-performance-tags",
        path: "/tags?page=1&per_page=20",
    },
    BenchmarkRoute {
        label: "ui-performance-customers",
        path: "/customers?page=1&per_page=20",
    },
    BenchmarkRoute {
        label: "ui-performance-warehouses",
        path: "/warehouses?page=1&per_page=20",
    },
    BenchmarkRoute {
        label: "ui-performance-orders",
        path: "/orders?page=1&per_page=20",
    },
    BenchmarkRoute {
        label: "ui-performance-learning",
        path: "/learning/chapters",
    },
];
