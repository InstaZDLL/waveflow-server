//! How far the one download that runs has got.
//!
//! One download runs at a time ([`super::download_line`]), so there is one
//! figure to keep, and it lives in memory: it is worth nothing once the
//! download ends, and a server that stops loses the download with it.
//!
//! The figure is kept for as long as the download holds its turn, to the
//! write that records its end. So an episode that is `downloading` and has
//! none has not had its turn yet — or, far more rarely, has had it and
//! could not be recorded: a row left `downloading` by a database that
//! refused both writes, which a give-back or the next start resets. A
//! reader is told what is known, that there is no measure, and not more.

use std::sync::{Arc, Mutex, PoisonError};

use uuid::Uuid;

/// What has arrived of an episode's file, and how much its host announced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Progress {
    pub(super) episode: Uuid,
    /// The attempt this figure is of. An episode given back and asked for
    /// again names another, and is not shown the first one's bytes while
    /// that one is still being stopped.
    pub(super) attempt: Uuid,
    pub(super) received: u64,
    /// The `Content-Length` of the answer. A host that streams without one
    /// leaves it unknown, and the download is then measured against nothing.
    pub(super) expected: Option<u64>,
}

/// The figure of the download that runs, shared with whoever reads episodes.
#[derive(Debug, Clone, Default)]
pub(super) struct DownloadProgress(Arc<Mutex<Option<Progress>>>);

impl DownloadProgress {
    /// Names the episode whose turn has come. The figure is this one's
    /// until what is returned is dropped, however the download ends.
    pub(super) fn begin(&self, episode: Uuid, attempt: Uuid) -> Running {
        self.write(Some(Progress {
            episode,
            attempt,
            received: 0,
            expected: None,
        }));
        Running {
            progress: self.clone(),
            episode,
            attempt,
        }
    }

    /// The download that runs, if one does.
    pub(super) fn read(&self) -> Option<Progress> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self, progress: Option<Progress>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = progress;
    }
}

/// A download on its way. Dropping it says that none runs.
#[derive(Debug)]
pub(super) struct Running {
    progress: DownloadProgress,
    episode: Uuid,
    attempt: Uuid,
}

impl Running {
    /// What has arrived so far, and what the host said would.
    pub(super) fn report(&self, received: u64, expected: Option<u64>) {
        self.progress.write(Some(Progress {
            episode: self.episode,
            attempt: self.attempt,
            received,
            expected,
        }));
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.progress.write(None);
    }
}
