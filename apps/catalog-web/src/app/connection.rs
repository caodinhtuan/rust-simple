//! One health probe shared by the header and sidebar.
use crate::{api, i18n::I18n};
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub(super) struct ApiConnection(RwSignal<Option<bool>>);

impl ApiConnection {
    pub fn label(self, i18n: I18n) -> String {
        i18n.text(match self.0.get() {
            None => "ui-api-checking",
            Some(true) => "ui-api-connected",
            Some(false) => "ui-api-disconnected",
        })
    }

    pub fn color(self) -> &'static str {
        match self.0.get() {
            None => "#fbbf24",
            Some(true) => "#34d399",
            Some(false) => "#f87171",
        }
    }

    pub fn connected(self) -> bool {
        self.0.get() == Some(true)
    }

    pub fn offline(self) -> bool {
        self.0.get() == Some(false)
    }

    pub fn checking(self) -> bool {
        self.0.get().is_none()
    }
}

pub(super) fn provide_api_connection() {
    let api_connected = RwSignal::new(None::<bool>);
    let checking = RwSignal::new(false);
    let backoff_stage = RwSignal::new(0_u8);
    let failures_in_stage = RwSignal::new(0_u8);
    let stage_attempt_limit = RwSignal::new(random_attempt_limit(0));
    let ticks_until_next_probe = RwSignal::new(0_u16);
    let health_request =
        StoredValue::new_local(None::<web_sys::AbortController>);
    let check_connection = move || {
        if checking.get_untracked() {
            return;
        }
        let ticks = ticks_until_next_probe.get_untracked();
        if ticks > 0 {
            ticks_until_next_probe.set(ticks - 1);
            return;
        }
        let Ok(controller) = web_sys::AbortController::new() else {
            api_connected.set(Some(false));
            record_failed_probe(
                backoff_stage,
                failures_in_stage,
                stage_attempt_limit,
                ticks_until_next_probe,
            );
            return;
        };
        health_request.set_value(Some(controller.clone()));
        checking.set(true);
        leptos::task::spawn_local(async move {
            let connected = api::check_ping(&controller).await;
            api_connected.try_set(Some(connected));
            checking.try_set(false);
            if connected {
                backoff_stage.try_set(0);
                failures_in_stage.try_set(0);
                stage_attempt_limit.try_set(random_attempt_limit(0));
                ticks_until_next_probe.try_set(0);
            } else {
                record_failed_probe(
                    backoff_stage,
                    failures_in_stage,
                    stage_attempt_limit,
                    ticks_until_next_probe,
                );
            }
        });
    };
    check_connection();
    let health_interval = set_interval_with_handle(
        check_connection,
        std::time::Duration::from_secs(5),
    )
    .ok();
    on_cleanup(move || {
        if let Some(interval) = health_interval {
            interval.clear();
        }
        if let Some(controller) = health_request.get_value() {
            controller.abort();
        }
    });
    provide_context(ApiConnection(api_connected));
}

fn record_failed_probe(
    backoff_stage: RwSignal<u8>,
    failures_in_stage: RwSignal<u8>,
    stage_attempt_limit: RwSignal<u8>,
    ticks_until_next_probe: RwSignal<u16>,
) {
    let failures = failures_in_stage.get_untracked().saturating_add(1);
    let mut stage = backoff_stage.get_untracked();
    let attempt_limit = stage_attempt_limit.get_untracked();
    if failures >= attempt_limit {
        stage = stage.saturating_add(1).min(3);
        failures_in_stage.set(0);
        stage_attempt_limit.set(random_attempt_limit(stage));
    } else {
        failures_in_stage.set(failures);
    }
    backoff_stage.set(stage);

    let delay_seconds = match stage {
        0 => 5,
        1 => 60,
        2 => 5 * 60,
        _ => 10 * 60,
    };
    ticks_until_next_probe.set(delay_seconds / 5 - 1);
}

fn random_attempt_limit(stage: u8) -> u8 {
    let random = js_sys::Math::random();
    match stage {
        // Keep the initial five-second checks evenly distributed.
        0 => (random * 6.0).floor() as u8 + 5,
        // Squaring the sample biases one-minute checks toward five attempts.
        1 => (random.powf(2.0) * 6.0).floor() as u8 + 5,
        // 25%-70% through the 5-10 range maps to integer values 6-8.
        2 => (random * 3.0).floor() as u8 + 6,
        // Keep ten-minute checks in the upper portion of the range, 7-10.
        _ => (random * 4.0).floor() as u8 + 7,
    }
}
