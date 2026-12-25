//! Composition root for independently configured, typed database backends.
use axum::{
    Json, Router,
    extract::Query,
    http::{StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use serde::{Deserialize, Serialize};
use std::future::Future;

mod backends;
use backends::Backends;

pub mod registry;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Version {
    pub version: &'static str,
    pub engine: &'static str,
    pub prefix: &'static str,
}

fn compiled_versions() -> Vec<Version> {
    registry::all_metadata()
}

fn version_number(value: &str) -> Option<u32> {
    let digits = value.strip_prefix('v')?;
    if digits.starts_with('0')
        || !digits.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    digits.parse().ok()
}

pub fn enabled_versions(
    value: &str,
) -> Result<std::collections::BTreeSet<String>, String> {
    registry::enabled(value)
}

pub struct Application {
    pub router: Router,
    backends: Backends,
}

impl Application {
    pub async fn close(&self) {
        self.backends.close().await;
    }
}

#[derive(Deserialize)]
struct VersionRequest {
    requested: String,
}

#[derive(Serialize)]
struct ResolvedVersion<'a> {
    requested: &'a str,
    effective: &'static str,
    prefix: &'static str,
}

async fn resolve_version<F, Probe>(
    versions: &[Version],
    requested: &str,
    is_ready: F,
) -> impl IntoResponse + use<F, Probe>
where
    F: Fn(Version) -> Probe,
    Probe: Future<Output = bool>,
{
    let no_store = [(header::CACHE_CONTROL, "no-store")];
    let Some(number) = version_number(requested) else {
        return (no_store, crate::AppError::InvalidQuery).into_response();
    };

    for candidate in [number, number - 1] {
        let Some(version) = versions
            .iter()
            .copied()
            .find(|version| version_number(version.version) == Some(candidate))
        else {
            continue;
        };
        if is_ready(version).await {
            if version.version != requested {
                tracing::info!(
                    requested,
                    effective = version.version,
                    "API version fallback"
                );
            }
            let result = ResolvedVersion {
                requested,
                effective: version.version,
                prefix: version.prefix,
            };
            return (no_store, Json(result)).into_response();
        }
    }

    (
        StatusCode::SERVICE_UNAVAILABLE,
        no_store,
        Json(crate::error::ApiErrorResponse {
            error: crate::error::ApiErrorDetail {
                code: "api_version_unavailable".into(),
                message: "Requested API version and its immediate predecessor are unavailable".into(),
                fields: None,
            },
        }),
    ).into_response()
}

pub fn capabilities(versions: Vec<Version>) -> Router {
    capabilities_with_readiness(versions, |_| async { true })
}

fn capabilities_with_readiness<F, Probe>(
    versions: Vec<Version>,
    is_ready: F,
) -> Router
where
    F: Fn(Version) -> Probe + Clone + Send + Sync + 'static,
    Probe: Future<Output = bool> + Send + 'static,
{
    let resolvable = versions.clone();
    let links = versions
        .iter()
        .map(|v| {
            format!(
                "<p><a href='/docs/{}/'>API {} · {}</a></p>",
                v.version, v.version, v.engine
            )
        })
        .collect::<String>();
    Router::new()
        .route("/health", get(crate::health))
        .route("/ping", get(crate::ping))
        .route(
            "/api/versions",
            get(move || async move {
                Json(serde_json::json!({"versions": versions}))
            }),
        )
        .route(
            "/api/versions/resolve",
            get(move |Query(query): Query<VersionRequest>| async move {
                resolve_version(&resolvable, &query.requested, is_ready).await
            }),
        )
        .route(
            "/docs",
            get({
                let links = links.clone();
                move || async move { axum::response::Html(links) }
            }),
        )
        .route(
            "/docs/",
            get(move || async move { axum::response::Html(links) }),
        )
}

pub async fn initialize() -> Result<Application, Box<dyn std::error::Error>> {
    let default = compiled_versions()
        .iter()
        .map(|version| version.version)
        .collect::<Vec<_>>()
        .join(",");
    let enabled = enabled_versions(
        &std::env::var("API_ENABLED_VERSIONS").unwrap_or(default),
    )?;
    let bind = std::env::var("BIND_ADDR")?;
    let cors = std::env::var("CORS_ALLOWED_ORIGIN")?;
    let origins = crate::shared::cors::parse_origins(&cors)
        .ok_or("invalid CORS_ALLOWED_ORIGIN")?;
    let descriptors = registry::select(registry::COMPILED, &enabled);
    let mut app =
        Application { router: Router::new(), backends: Backends::default() };
    let setup: Result<(), Box<dyn std::error::Error>> = async {
        for backend in registry::required_backends(&descriptors) {
            app.backends
                .initialize(backend, &bind, &cors, descriptors.len())
                .await?;
        }
        Ok(())
    }
    .await;
    if let Err(error) = setup {
        app.close().await;
        return Err(error);
    }
    let mut versions = Vec::new();
    for descriptor in descriptors {
        if let Some(router) =
            (descriptor.router)(&app.backends, origins.clone())
        {
            let version = descriptor.metadata;
            app.router = std::mem::take(&mut app.router).merge(router);
            versions.push(version);
            tracing::info!(
                version = version.version,
                prefix = version.prefix,
                "backend ready"
            );
        }
    }
    let backends = app.backends.clone();
    let capability_routes =
        capabilities_with_readiness(versions, move |version| {
            let backends = backends.clone();
            async move {
                match registry::find(version.version) {
                    Some(descriptor) => {
                        backends.is_ready(descriptor.backend).await
                    }
                    None => false,
                }
            }
        });
    app.router = std::mem::take(&mut app.router)
        .merge(capability_routes)
        .fallback(|| async { crate::AppError::RouteNotFound })
        .method_not_allowed_fallback(|| async {
            crate::AppError::MethodNotAllowed
        })
        .layer(
            tower_http::cors::CorsLayer::new()
                .allow_origin(origins)
                .allow_methods([
                    axum::http::Method::GET,
                    axum::http::Method::POST,
                    axum::http::Method::PUT,
                    axum::http::Method::PATCH,
                    axum::http::Method::DELETE,
                ])
                .allow_headers([axum::http::header::CONTENT_TYPE]),
        );
    Ok(app)
}

pub fn database_url(
    version: &str,
    count: usize,
) -> Result<String, Box<dyn std::error::Error>> {
    let name = format!("DATABASE_URL_{}", version.to_uppercase());
    match std::env::var(&name) {
        Ok(url) => Ok(url),
        Err(_) if count == 1 => {
            tracing::warn!(
                version,
                "DATABASE_URL fallback is deprecated; use version-specific setting"
            );
            Ok(std::env::var("DATABASE_URL")
                .map_err(|_| format!("missing {name}"))?)
        }
        Err(_) => Err(format!(
            "missing {name}; dual mode requires separate database URLs"
        )
        .into()),
    }
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn ping_returns_no_content() {
        use axum::{
            body::{Body, to_bytes},
            http::{Request, StatusCode},
        };
        use tower::ServiceExt;

        let response = super::capabilities(Vec::new())
            .oneshot(Request::get("/ping").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert!(to_bytes(response.into_body(), 1).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn resolves_only_the_requested_version_or_its_immediate_predecessor()
    {
        use axum::{
            body::{Body, to_bytes},
            http::{Request, StatusCode},
        };
        use tower::ServiceExt;

        let versions = vec![
            super::Version {
                version: "v1",
                engine: "SQLite",
                prefix: "/api/v1",
            },
            super::Version {
                version: "v3",
                engine: "PostgreSQL",
                prefix: "/api/v3",
            },
            super::Version {
                version: "v9",
                engine: "PostgreSQL",
                prefix: "/api/v9",
            },
            super::Version {
                version: "v4",
                engine: "PostgreSQL",
                prefix: "/api/v4",
            },
        ];
        let router = super::capabilities_with_readiness(
            versions,
            |version| async move { version.version != "v4" },
        );
        for (requested, status, effective) in [
            ("v1", StatusCode::OK, Some("v1")),
            ("v2", StatusCode::OK, Some("v1")),
            ("v3", StatusCode::OK, Some("v3")),
            ("v4", StatusCode::OK, Some("v3")),
            ("v5", StatusCode::SERVICE_UNAVAILABLE, None),
            ("v10", StatusCode::OK, Some("v9")),
            ("v0", StatusCode::BAD_REQUEST, None),
            ("v01", StatusCode::BAD_REQUEST, None),
            ("latest", StatusCode::BAD_REQUEST, None),
        ] {
            let response = router
                .clone()
                .oneshot(
                    Request::get(format!(
                        "/api/versions/resolve?requested={requested}"
                    ))
                    .body(Body::empty())
                    .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), status, "{requested}");
            if let Some(effective) = effective {
                let body = to_bytes(response.into_body(), 1024).await.unwrap();
                let result: serde_json::Value =
                    serde_json::from_slice(&body).unwrap();
                assert_eq!(result["requested"], requested);
                assert_eq!(result["effective"], effective);
                assert_eq!(result["prefix"], format!("/api/{effective}"));
            }
        }
    }

    #[tokio::test]
    async fn resolver_does_not_skip_a_missing_predecessor() {
        use axum::{
            body::Body,
            http::{Request, StatusCode},
        };
        use tower::ServiceExt;

        for (available, requested) in [("v1", "v3"), ("v2", "v4")] {
            let response = super::capabilities(vec![super::Version {
                version: available,
                engine: "test",
                prefix: "/api/test",
            }])
            .oneshot(
                Request::get(format!(
                    "/api/versions/resolve?requested={requested}"
                ))
                .body(Body::empty())
                .unwrap(),
            )
            .await
            .unwrap();
            assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        }
    }

    #[test]
    fn invalid_or_uncompiled_versions_fail_before_database_setup() {
        for value in ["", "v3", "v1,", "v2,v3"] {
            assert!(super::enabled_versions(value).is_err());
        }
        assert_eq!(
            super::enabled_versions("v1").is_ok(),
            cfg!(feature = "sqlite")
        );
        assert_eq!(
            super::enabled_versions("v2").is_ok(),
            cfg!(feature = "postgres")
        );
        assert_eq!(
            super::enabled_versions("v1,v2").is_ok(),
            cfg!(all(feature = "sqlite", feature = "postgres"))
        );
    }
}
