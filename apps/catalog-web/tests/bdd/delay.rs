use std::{
    future::{Future, poll_fn},
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    task::Poll,
    time::Duration,
};

pub fn parse_delay(value: Option<&str>) -> Duration {
    Duration::from_millis(
        value
            .and_then(|value| value.parse::<u64>().ok())
            // Tokio's timer must be able to represent the resulting deadline.
            .filter(|ms| {
                std::time::Instant::now()
                    .checked_add(Duration::from_millis(*ms))
                    .is_some()
            })
            .unwrap_or(0),
    )
}

pub async fn after_step(step: impl Future<Output = ()>, delay: Duration) {
    if delay.is_zero() {
        step.await;
        return;
    }
    let mut step = std::pin::pin!(step);
    // Preserve Cucumber's panic handling, but pause before reporting a failed step too.
    let result = poll_fn(|cx| {
        match catch_unwind(AssertUnwindSafe(|| step.as_mut().poll(cx))) {
            Ok(Poll::Pending) => Poll::Pending,
            Ok(Poll::Ready(())) => Poll::Ready(Ok(())),
            Err(panic) => Poll::Ready(Err(panic)),
        }
    })
    .await;
    tokio::time::sleep(delay).await;
    if let Err(panic) = result {
        resume_unwind(panic);
    }
}
