//! Whose turn it is to download (RFC-035 decision 10).

use std::collections::VecDeque;
use std::sync::Arc;

/// How many downloads of managers may follow one another while a listener
/// waits.
const MANAGER_TURNS: u32 = 2;

/// One download at a time, and who is next.
///
/// Two lines and one turn. When a download ends the turn goes to the oldest
/// of the managers' line, or to the oldest of the listeners' when no manager
/// waits or when [`MANAGER_TURNS`] downloads of managers followed one another
/// while a listener waited. In memory: at boot every `downloading` episode is
/// back to `new` and the lines start empty.
#[derive(Clone, Default)]
pub(super) struct DownloadLine {
    state: Arc<std::sync::Mutex<LineState>>,
}

#[derive(Default)]
struct LineState {
    running: bool,
    managers: VecDeque<tokio::sync::oneshot::Sender<()>>,
    listeners: VecDeque<tokio::sync::oneshot::Sender<()>>,
    /// Downloads of managers that started while a listener waited, since the
    /// last listener's.
    managers_in_a_row: u32,
}

/// The turn to download. Dropping it passes the turn on.
pub(super) struct Turn {
    state: Arc<std::sync::Mutex<LineState>>,
}

impl DownloadLine {
    /// Waits for the turn.
    pub(super) async fn turn(&self, manager: bool) -> Turn {
        let waiting = {
            let mut state = self.state.lock().unwrap_or_else(|held| held.into_inner());
            if state.running {
                let (sender, receiver) = tokio::sync::oneshot::channel();
                if manager {
                    state.managers.push_back(sender);
                } else {
                    state.listeners.push_back(sender);
                }
                Some(receiver)
            } else {
                state.running = true;
                None
            }
        };
        if let Some(receiver) = waiting {
            // The sender is dropped only with the line itself, and then no
            // other download runs either.
            let _ = receiver.await;
        }
        Turn {
            state: self.state.clone(),
        }
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut state = self.state.lock().unwrap_or_else(|held| held.into_inner());
        loop {
            let listeners_turn = !state.listeners.is_empty()
                && (state.managers.is_empty() || state.managers_in_a_row >= MANAGER_TURNS);
            let next = if listeners_turn {
                state.managers_in_a_row = 0;
                state.listeners.pop_front()
            } else if let Some(next) = state.managers.pop_front() {
                if state.listeners.is_empty() {
                    state.managers_in_a_row = 0;
                } else {
                    state.managers_in_a_row += 1;
                }
                Some(next)
            } else {
                None
            };
            match next {
                // Its task is gone, and nobody will take the turn it was
                // handed: the next one, then.
                Some(sender) => {
                    if sender.send(()).is_ok() {
                        return;
                    }
                }
                None => {
                    state.running = false;
                    state.managers_in_a_row = 0;
                    return;
                }
            }
        }
    }
}
