//! Small HTTP boundary between UI components and the Catalog REST API.
//!
//! Components pass relative API paths to these helpers so base-URL handling,
//! JSON encoding, and API error formatting stay consistent across the app.

use gloo_net::http::Request;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

pub use crate::api_url::{API_BASE_URL, origin_url, url};

// Cache only bounded lookup reads, scoped to this browser app instance.
thread_local! {
    static LOOKUP_CACHE: RefCell<HashMap<String, (f64, String)>> = RefCell::new(HashMap::new());
    static CACHE_EPOCH: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
fn invalidate_lookups() {
    LOOKUP_CACHE.with(|cache| cache.borrow_mut().clear());
    CACHE_EPOCH.with(|epoch| epoch.set(epoch.get().wrapping_add(1)));
}
struct ReadTimeout(leptos::prelude::TimeoutHandle);
impl Drop for ReadTimeout {
    fn drop(&mut self) {
        self.0.clear();
    }
}

/// Probe the server without cached responses or user-facing error toasts.
pub async fn check_ping(controller: &web_sys::AbortController) -> bool {
    let abort = controller.clone();
    let Ok(timer) = leptos::prelude::set_timeout_with_handle(
        move || abort.abort(),
        std::time::Duration::from_secs(5),
    ) else {
        return false;
    };
    let _timer = ReadTimeout(timer);
    Request::get(&origin_url("/ping"))
        .cache(web_sys::RequestCache::NoStore)
        .abort_signal(Some(&controller.signal()))
        .send()
        .await
        .is_ok_and(|response| response.status() == 204)
}

/// Wrapper matching the API's standard `{ "error": ... }` response envelope.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct ApiErrorEnvelope {
    pub error: ApiErrorDetail,
}

/// Fields returned for a failed API request, including optional validation details.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct ApiErrorDetail {
    pub code: String,
    pub message: String,
    pub fields: Option<std::collections::BTreeMap<String, String>>,
}

/// A request failure that preserves field-level validation messages.
#[derive(Clone, Debug)]
pub struct ApiRequestError {
    pub message: String,
    pub fields: BTreeMap<String, String>,
}

/// Send a GET request and deserialize a successful JSON response into `T`.
#[cfg(feature = "lab")]
pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    get_inner(path, true, None).await
}

/// Scoped screens render read failures inline. Obsolete reads never emit global toasts.
pub async fn get_for_scope<T: DeserializeOwned>(
    path: &str,
    ticket: &crate::request_scope::Ticket,
) -> Result<T, String> {
    if !ticket.is_current() {
        return Err(String::new());
    }
    get_inner(path, false, Some(ticket)).await
}

async fn get_inner<T: DeserializeOwned>(
    path: &str,
    notify: bool,
    ticket: Option<&crate::request_scope::Ticket>,
) -> Result<T, String> {
    let notice = |message: String| {
        if notify { report_error(message) } else { message }
    };
    let cacheable = path.starts_with("/lookups/");
    let cached_body = if cacheable {
        LOOKUP_CACHE.with(|cache| {
            cache
                .borrow()
                .get(path)
                .filter(|(time, _)| js_sys::Date::now() - *time < 30_000.0)
                .map(|(_, body)| body.clone())
        })
    } else {
        None
    };
    if let Some(body) = cached_body {
        return serde_json::from_str(&body).map_err(|e| notice(e.to_string()));
    }
    let epoch = CACHE_EPOCH.with(|epoch| epoch.get());
    let controller = web_sys::AbortController::new()
        .map_err(|e| notice(format!("{e:?}")))?;
    let _registration =
        ticket.map(|ticket| ticket.register_read(controller.clone()));
    let abort = controller.clone();
    let timer = leptos::prelude::set_timeout_with_handle(
        move || abort.abort(),
        std::time::Duration::from_secs(15),
    )
    .map_err(|e| notice(format!("{e:?}")))?;
    let _timer = ReadTimeout(timer);
    let read_failure = |message: String| {
        if ticket.is_some_and(|ticket| !ticket.is_current()) {
            return String::new();
        }
        notice(if controller.signal().aborted() {
            "Request timed out. Retry to reload.".to_owned()
        } else {
            message
        })
    };
    let response = Request::get(&url(path))
        .abort_signal(Some(&controller.signal()))
        .send()
        .await
        .map_err(|error| read_failure(error.to_string()))?;
    if !response.ok() {
        return Err(read_api_error_with_notice(response, notify).await.message);
    }
    let body = response
        .text()
        .await
        .map_err(|error| read_failure(error.to_string()))?;
    if ticket.is_some_and(|ticket| !ticket.is_current()) {
        return Err(String::new());
    }
    let result = serde_json::from_str::<T>(&body)
        .map_err(|error| notice(error.to_string()))?;
    if cacheable && CACHE_EPOCH.with(|current| current.get() == epoch) {
        LOOKUP_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if cache.len() >= 64 {
                cache.clear();
            }
            cache.insert(path.to_owned(), (js_sys::Date::now(), body));
        });
    }
    Ok(result)
}

/// Send a JSON POST request, typically used to create a new resource.
pub async fn post<B: Serialize, T: DeserializeOwned>(
    path: &str,
    body: &B,
) -> Result<T, String> {
    post_validated(path, body)
        .await
        .map_err(|error| error.message)
}

/// Send an action POST without CRUD toasts so callers can handle failures inline.
pub async fn post_action<B: Serialize, T: DeserializeOwned>(
    path: &str,
    body: &B,
) -> Result<T, String> {
    let request = Request::post(&url(path))
        .json(body)
        .map_err(|error| error.to_string())?;
    let response = request.send().await.map_err(|error| error.to_string())?;
    if !response.ok() {
        return Err(read_api_error_with_notice(response, false).await.message);
    }
    response.json().await.map_err(|error| error.to_string())
}

/// Send an action POST with no request body and handle errors inline.
pub async fn post_action_empty<T: DeserializeOwned>(
    path: &str,
) -> Result<T, String> {
    let response = Request::post(&url(path))
        .send()
        .await
        .map_err(|error| error.to_string())?;
    if !response.ok() {
        return Err(read_api_error_with_notice(response, false).await.message);
    }
    response.json().await.map_err(|error| error.to_string())
}

/// Send a JSON POST while preserving API validation errors for form fields.
pub async fn post_validated<B: Serialize, T: DeserializeOwned>(
    path: &str,
    body: &B,
) -> Result<T, ApiRequestError> {
    mutate_validated(Request::post(&url(path)), body).await
}

/// Send a JSON PUT request, typically used to replace/update a resource.
pub async fn put<B: Serialize, T: DeserializeOwned>(
    path: &str,
    body: &B,
) -> Result<T, String> {
    put_validated(path, body)
        .await
        .map_err(|error| error.message)
}

/// Send a JSON PUT while preserving API validation errors for form fields.
pub async fn put_validated<B: Serialize, T: DeserializeOwned>(
    path: &str,
    body: &B,
) -> Result<T, ApiRequestError> {
    mutate_validated(Request::put(&url(path)), body).await
}

pub async fn patch_validated<B: Serialize, T: DeserializeOwned>(
    path: &str,
    body: &B,
) -> Result<T, ApiRequestError> {
    mutate_validated(Request::patch(&url(path)), body).await
}

async fn mutate_validated<B: Serialize, T: DeserializeOwned>(
    request: gloo_net::http::RequestBuilder,
    body: &B,
) -> Result<T, ApiRequestError> {
    invalidate_lookups();
    let request = request
        .json(body)
        .map_err(|error| request_error(error.to_string()))?;
    let response = request
        .send()
        .await
        .map_err(|error| request_error(error.to_string()))?;
    let result = send_json_validated(response).await;
    if result.is_ok() {
        invalidate_lookups();
        crate::components::toast::notify_success("ui-api-operation-success");
    }
    result
}

/// Delete a resource; successful delete responses do not need a JSON body.
pub async fn delete(path: &str) -> Result<(), String> {
    invalidate_lookups();
    let response = Request::delete(&url(path))
        .send()
        .await
        .map_err(|error| report_error(error.to_string()))?;
    if response.ok() {
        invalidate_lookups();
        crate::components::toast::notify_success("ui-deleted-success");
        Ok(())
    } else {
        Err(read_api_error(response).await.message)
    }
}

async fn send_json_validated<T: DeserializeOwned>(
    response: gloo_net::http::Response,
) -> Result<T, ApiRequestError> {
    if !response.ok() {
        return Err(read_api_error(response).await);
    }
    response
        .json()
        .await
        .map_err(|error| request_error(error.to_string()))
}

fn report_error(message: String) -> String {
    crate::components::toast::notify_error(message.clone());
    message
}

fn request_error(message: String) -> ApiRequestError {
    report_error(message.clone());
    ApiRequestError { message, fields: BTreeMap::new() }
}

/// Convert the API error envelope into a user-readable message.
///
/// Validation field errors are appended to the main message. If the server
/// returns a non-JSON error (for example, a proxy error), the HTTP status is
/// still shown rather than hiding the failure.
async fn read_api_error(response: gloo_net::http::Response) -> ApiRequestError {
    read_api_error_with_notice(response, true).await
}

async fn read_api_error_with_notice(
    response: gloo_net::http::Response,
    notify: bool,
) -> ApiRequestError {
    let status = response.status();
    match response.json::<ApiErrorEnvelope>().await {
        Ok(body) => {
            let fields = body.error.fields.unwrap_or_default();
            let detail = fields
                .iter()
                .map(|(field, message)| format!("{field}: {message}"))
                .collect::<Vec<_>>()
                .join("; ");
            let message = if detail.is_empty() {
                body.error.message.clone()
            } else {
                format!("{}: {detail}", body.error.message)
            };
            if notify && fields.is_empty() {
                crate::components::toast::notify_api_error(
                    &body.error.code,
                    message.clone(),
                );
            }
            ApiRequestError { message, fields }
        }
        Err(_) => {
            let message = format!("API request failed (HTTP {status})");
            if notify {
                crate::components::toast::notify_error(message.clone());
            }
            ApiRequestError { message, fields: BTreeMap::new() }
        }
    }
}
