//! The signal that takes the server down, awaited once and shared.

use std::{future::Future, time::Duration};

use tokio::sync::watch;

/// What the HTTP listeners let pass between the signal and their own stop.
const LISTENERS_GRACE: Duration = Duration::from_millis(25);

/// The one wait for the signal, and everything that stops on it.
///
/// Once, because waiting for it at all takes the signal's default action away
/// from the process. Were each task to wait on its own, a stop asked for while
/// only some of them did would end those alone, and the server would go on.
/// Whoever asks here after the signal came is told at once.
#[derive(Clone)]
pub struct Stopping(watch::Receiver<bool>);

impl Stopping {
    /// Waits for Ctrl-C or SIGTERM from here on.
    pub fn listen() -> Self {
        Self::on(signal())
    }

    /// The same on any event, for a test to choose.
    pub fn on(event: impl Future<Output = ()> + Send + 'static) -> Self {
        let (asked, stopping) = watch::channel(false);
        tokio::spawn(async move {
            event.await;
            asked.send_replace(true);
        });
        Self(stopping)
    }

    /// Whether the stop was asked for.
    pub fn is_asked(&self) -> bool {
        *self.0.borrow()
    }

    /// Resolves as soon as the stop is asked for.
    pub fn asked(&self) -> impl Future<Output = ()> + Send + 'static {
        let mut stopping = self.0.clone();
        async move {
            // An event that was abandoned, its task gone, stops nothing.
            if stopping.wait_for(|asked| *asked).await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    }

    /// Resolves when the HTTP listeners are to stop taking connections.
    pub fn listeners_asked(&self) -> impl Future<Output = ()> + Send + 'static {
        let asked = self.asked();
        async move {
            asked.await;
            tokio::time::sleep(LISTENERS_GRACE).await;
        }
    }
}

/// The first Ctrl-C, or the first SIGTERM where there is one.
async fn signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %error, "failed to install Ctrl-C handler");
            // Not being able to hear of a stop is not being asked for one.
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(error = %error, "failed to install terminate handler");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

#[cfg(test)]
mod tests;
