//! When those who wait on the stop hear of it.

use std::time::Duration;

use tokio::{sync::oneshot, time::timeout};

use super::{Stopping, LISTENERS_GRACE};

const SOON: Duration = Duration::from_secs(5);

#[tokio::test]
async fn everyone_hears_of_the_stop_whenever_they_asked() {
    let (stop, stopped) = oneshot::channel::<()>();
    let stopping = Stopping::on(async move {
        let _ = stopped.await;
    });
    let early = tokio::spawn(stopping.asked());
    let listener = tokio::spawn(stopping.listeners_asked());
    assert!(!stopping.is_asked());
    assert!(timeout(Duration::from_millis(50), stopping.asked())
        .await
        .is_err());
    assert!(!early.is_finished() && !listener.is_finished());

    let sent = std::time::Instant::now();
    stop.send(()).unwrap();
    timeout(SOON, early).await.unwrap().unwrap();
    timeout(SOON, listener).await.unwrap().unwrap();
    // The listeners hear of it a moment later than the rest.
    assert!(sent.elapsed() >= LISTENERS_GRACE);
    // One that asks once it is over has missed nothing.
    assert!(stopping.is_asked());
    timeout(SOON, stopping.asked()).await.unwrap();
    timeout(SOON, stopping.listeners_asked()).await.unwrap();
}
