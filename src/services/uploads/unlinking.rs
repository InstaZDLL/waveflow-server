//! The names being unlinked (RFC-036 decision 8, *Removals out of the writer
//! gate*).
//!
//! A file under a final name is unlinked outside the writer gate, so that a
//! disk that never answers holds no write. What protects the name meanwhile
//! is this set: entered under the gate, in the hold that asked who is on
//! the name, and read under the gate by whatever puts a file under one.
//!
//! In memory, and not beside the record of the removal. That a file is to go
//! stays true across a stop of the server, and the record says it. That an
//! unlink of the name may land at any moment is true only of the process
//! whose unlink it is, for as long as the call runs: written to the
//! database it would outlive the unlink at the first write that failed, and
//! close the name to every commit until the server was started again.

use super::*;

/// The files being unlinked now, each with the library it is removed for.
pub(in crate::services) type Unlinking =
    Arc<std::sync::Mutex<std::collections::BTreeMap<PathBuf, String>>>;

fn names(
    set: &Unlinking,
) -> std::sync::MutexGuard<'_, std::collections::BTreeMap<PathBuf, String>> {
    set.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A name in the set, for as long as this lives: it leaves on every way out
/// of what entered it, the unlink returned or not. A name left behind would
/// be closed to every commit until the server was started again.
pub(super) struct BeingUnlinked {
    set: Unlinking,
    file: PathBuf,
}

impl Drop for BeingUnlinked {
    fn drop(&mut self) {
        names(&self.set).remove(&self.file);
    }
}

impl DomainServices {
    /// Whether an unlink of this file may land at any moment. Asked by
    /// whatever is about to put a file under the name, which is on the name
    /// already, a session or a publication the removal's question finds: no
    /// name is entered under it from then on, so what it reads is a name
    /// entered before, there or gone, and it needs no gate to read it.
    pub(in crate::services) fn is_being_unlinked(&self, file: &std::path::Path) -> bool {
        names(&self.unlinking).contains_key(file)
    }

    /// Whether a file of this library is being unlinked: its root is not
    /// moved, and it is not deleted, until that has returned.
    pub(in crate::services) fn unlinking_in_library(&self, library_id: Uuid) -> bool {
        let library = library_id.to_string();
        names(&self.unlinking).values().any(|held| *held == library)
    }

    /// How many unlinks of a final name are out now. Exposed because a name
    /// that never leaves the set has no other visible consequence than a
    /// commit refused for good, and so that a test can tell an unlink has
    /// been reached before it acts beside it.
    pub fn unlinks_in_flight(&self) -> usize {
        names(&self.unlinking).len()
    }

    /// Enters a name in the set. The caller holds the writer gate, has asked
    /// who is on the name in that hold, and calls nothing that can fail
    /// between this and the unlink.
    pub(super) fn enter_unlinking(&self, library_id: &str, file: PathBuf) -> BeingUnlinked {
        names(&self.unlinking).insert(file.clone(), library_id.to_owned());
        BeingUnlinked {
            set: Arc::clone(&self.unlinking),
            file,
        }
    }

    /// Holds every unlink of a final name from starting, for as long as the
    /// guard lives. Public so a test can stand in for a disk that does not
    /// answer; nothing in the server takes it.
    pub async fn hold_unlinks(&self) -> tokio::sync::OwnedRwLockWriteGuard<()> {
        Arc::clone(&self.unlink_pause).write_owned().await
    }

    /// The turn an unlink takes before it calls the disk: free, unless a
    /// test holds it.
    pub(super) async fn unlink_turn(&self) -> tokio::sync::OwnedRwLockReadGuard<()> {
        Arc::clone(&self.unlink_pause).read_owned().await
    }
}
