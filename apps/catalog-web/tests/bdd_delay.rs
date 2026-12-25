#[path = "bdd/delay.rs"]
mod delay;

use std::time::{Duration, Instant};

#[test]
fn parses_optional_milliseconds_without_accepting_invalid_values() {
    for value in [
        None,
        Some(""),
        Some("-1"),
        Some("oops"),
        Some("1.5"),
        Some("18446744073709551616"),
    ] {
        assert_eq!(delay::parse_delay(value), Duration::ZERO, "{value:?}");
    }
    for ms in [0, 500, 1000, 2000] {
        assert_eq!(
            delay::parse_delay(Some(&ms.to_string())),
            Duration::from_millis(ms)
        );
    }
}

#[tokio::test]
async fn pauses_after_completion_without_blocking_the_runtime() {
    let completed = std::cell::Cell::new(false);
    let heartbeat = std::cell::Cell::new(false);
    let finished = std::cell::Cell::new(false);
    let started = Instant::now();
    tokio::join!(
        async {
            delay::after_step(
                async { completed.set(true) },
                Duration::from_millis(40),
            )
            .await;
            finished.set(true);
        },
        async {
            assert!(completed.get(), "step runs before the delay");
            assert!(
                !finished.get(),
                "runtime remains available during the pause"
            );
            heartbeat.set(true);
        }
    );
    assert!(heartbeat.get());
    assert!(started.elapsed() >= Duration::from_millis(40));
}

#[tokio::test]
async fn preserves_failures_after_the_pause() {
    let started = Instant::now();
    let result = tokio::spawn(delay::after_step(
        async { panic!("original failure") },
        Duration::from_millis(25),
    ))
    .await
    .unwrap_err();
    assert_eq!(
        result.into_panic().downcast_ref::<&str>(),
        Some(&"original failure")
    );
    assert!(started.elapsed() >= Duration::from_millis(25));
}

#[tokio::test]
async fn default_delay_completes_without_a_timer() {
    delay::after_step(async {}, Duration::ZERO).await;
}
