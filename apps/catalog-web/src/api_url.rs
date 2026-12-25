//! URL construction shared by every API caller; the preferred version is build-time.

pub const API_BASE_URL: &str = env!("CATALOG_API_URL");
pub const API_VERSION: &str = env!("CATALOG_API_VERSION");

thread_local! {
    static RESOLVED_VERSION: std::cell::RefCell<Option<String>> = const {
        std::cell::RefCell::new(None)
    };
}

pub(crate) fn resolved_version() -> Option<String> {
    RESOLVED_VERSION.with(|version| version.borrow().clone())
}

pub(crate) fn set_resolved_version(effective: String) {
    RESOLVED_VERSION.with(|version| version.replace(Some(effective)));
}

pub(crate) fn swagger_url() -> String {
    let effective = resolved_version();
    origin_url(&format!(
        "/docs/{}/",
        effective.as_deref().unwrap_or(API_VERSION)
    ))
}

/// Unversioned endpoints such as health and Swagger live at the API origin.
pub fn origin_url(path: &str) -> String {
    join_origin(API_BASE_URL, path)
}
/// Callers provide resource paths, e.g. `/orders/42`, without an API prefix.
pub fn url(path: &str) -> String {
    RESOLVED_VERSION.with(|version| {
        let version = version.borrow();
        resource_url(
            API_BASE_URL,
            version.as_deref().unwrap_or(API_VERSION),
            path,
        )
    })
}

fn join_origin(origin: &str, path: &str) -> String {
    format!(
        "{}/{}",
        origin.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn resource_url(origin: &str, version: &str, path: &str) -> String {
    join_origin(
        origin,
        &format!("api/{version}/{}", path.trim_start_matches('/')),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versioned_resource_routes_preserve_the_configured_prefix() {
        for version in ["v1", "v2"] {
            for resource in [
                "orders/42/items/7",
                "customers/7/addresses?per_page=20",
                "lookups/products?q=rust%20book&status=active",
                "warehouses/3/inventory?product_id=9",
                "learning/chapters/1/run",
            ] {
                for origin in
                    ["https://api.example.com", "https://api.example.com/"]
                {
                    for path in [resource.to_owned(), format!("/{resource}")] {
                        assert_eq!(
                            resource_url(origin, version, &path),
                            format!(
                                "https://api.example.com/api/{version}/{resource}"
                            )
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn liveness_and_swagger_do_not_receive_a_version_prefix() {
        for endpoint in ["/ping", "/health", "/docs/"] {
            assert_eq!(
                join_origin("https://api.example.com/", endpoint),
                format!("https://api.example.com{endpoint}")
            );
        }
    }

    #[test]
    fn resolved_version_is_used_by_resources_and_swagger() {
        set_resolved_version("v42".to_owned());
        assert_eq!(
            url("/orders"),
            resource_url(API_BASE_URL, "v42", "/orders")
        );
        assert_eq!(swagger_url(), origin_url("/docs/v42/"));
        RESOLVED_VERSION.with(|version| version.replace(None));
    }

    #[test]
    fn public_helpers_use_embedded_configuration() {
        assert_eq!(
            url("/orders"),
            resource_url(API_BASE_URL, API_VERSION, "/orders")
        );
        assert_eq!(origin_url("/health"), join_origin(API_BASE_URL, "/health"));
    }
}
