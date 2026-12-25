//! Resolve the preferred API version before mounting business pages.

use crate::api_url;
use gloo_net::http::Request;
use leptos::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct ResolvedVersion {
    effective: String,
}

#[derive(Clone, Copy)]
pub struct VersionState {
    pub ready: RwSignal<bool>,
    pub error: RwSignal<bool>,
    pub checking: RwSignal<bool>,
}

impl VersionState {
    pub fn retry(self) {
        check_versions(self);
    }
}

pub fn provide_versions(
    connection: super::connection::ApiConnection,
) -> VersionState {
    let state = VersionState {
        ready: RwSignal::new(false),
        error: RwSignal::new(false),
        checking: RwSignal::new(false),
    };
    check_versions(state);
    Effect::new(move |was_offline| {
        let offline = connection.offline();
        if connection.connected()
            && (was_offline == Some(true) || state.error.get_untracked())
        {
            check_versions(state);
        }
        offline
    });
    state
}

fn check_versions(state: VersionState) {
    if state.checking.get_untracked() {
        return;
    }
    state.checking.set(true);
    leptos::task::spawn_local(async move {
        let result = async {
            let controller = web_sys::AbortController::new().map_err(|_| ())?;
            let abort = controller.clone();
            let timer = set_timeout_with_handle(
                move || abort.abort(),
                std::time::Duration::from_secs(5),
            )
            .map_err(|_| ())?;
            let endpoint = api_url::origin_url(&format!(
                "/api/versions/resolve?requested={}",
                api_url::API_VERSION
            ));
            let resolved = async {
                let response = Request::get(&endpoint)
                    .cache(web_sys::RequestCache::NoStore)
                    .abort_signal(Some(&controller.signal()))
                    .send()
                    .await
                    .map_err(|_| ())?;
                if !response.ok() {
                    return Err(());
                }
                response.json::<ResolvedVersion>().await.map_err(|_| ())
            }
            .await;
            timer.clear();
            resolved
        }
        .await;

        if let Ok(resolved) = result {
            let previous = api_url::resolved_version();
            if previous
                .as_ref()
                .is_some_and(|version| version != &resolved.effective)
            {
                // Start a fresh page before changing the API behind a resource ID or form.
                state.ready.set(false);
                if web_sys::window().is_none_or(|window| {
                    window.location().replace("/").is_err()
                }) {
                    state.error.set(true);
                    state.checking.set(false);
                }
                return;
            }
            api_url::set_resolved_version(resolved.effective);
            state.error.set(false);
            state.ready.set(true);
        } else {
            state.ready.set(false);
            state.error.set(true);
        }
        state.checking.set(false);
    });
}
