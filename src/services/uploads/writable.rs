//! Proving a library's root can take a file before it is asked to (RFC-036
//! decision 1).
//!
//! The managed folder is made on the first fragment, so a root the server's
//! account may not write to was only found out by a transfer that failed. The
//! same folder is made here, where the library is opened, and a file is
//! written into it and removed: the answer is the disk's, not a reading of
//! permission bits, which say nothing of a read-only mount or of a share that
//! maps the account onto another.

use super::*;

/// Makes the managed folder under `root` if it is missing, then writes a
/// byte to a new file in it and removes the file.
///
/// The root itself is never made: one that is not there is a library whose
/// disk is away, and creating it would put a folder where a mount belongs.
/// The probe carries no audio extension, so a walk that met it would not
/// index it, like a transfer's staging file.
///
/// **Nothing here follows a link, and nothing is truncated.** A library's
/// folder is where other people put files, and this runs at every boot with
/// the server's own rights: a link left there must not aim that write at the
/// database or the instance key. So the root and the managed folder are each
/// refused when they are a link, and the probe is made with `create_new`
/// under a name drawn for this one check: it can only ever make a file that
/// did not exist, nobody can have parked anything under a name not yet
/// drawn, and two checks of one folder at once (two requests, or a request
/// and the boot's) never meet on a name. What is not closed is a folder
/// swapped for a link between the look and the write, which would take
/// creations anchored on an open directory; it can make an empty folder or
/// a one-byte file where the server may write, and nothing else.
///
/// A byte is written and flushed, not only a name made: a volume out of
/// blocks or of quota lets an empty file be created and refuses its first
/// byte, which is what a transfer's first fragment would then meet.
///
/// The price is on a share that lets a file be made and not removed: the
/// check fails there, as it should, and each attempt leaves a file behind.
///
/// Blocking, with `std::fs`: every caller runs it on a thread of its own,
/// which a share that never answers cannot make the runtime wait for.
pub(crate) fn prove_writable_blocking(root: &std::path::Path) -> std::io::Result<()> {
    use std::io::Write;

    let own_directory = |path: &std::path::Path, what: &'static str| {
        // Read without following: a link to a directory is not one here.
        if std::fs::symlink_metadata(path)?.file_type().is_dir() {
            Ok(())
        } else {
            Err(std::io::Error::new(std::io::ErrorKind::NotADirectory, what))
        }
    };
    own_directory(root, "the library's root is not a directory of its own")?;
    let managed = root.join(MANAGED_DIR);
    match std::fs::create_dir(&managed) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    own_directory(&managed, "the managed folder is not a directory of its own")?;
    let probe = managed.join(format!("write-check-{}.probe", Uuid::new_v4()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)?;
    let written = file.write_all(b"\n").and_then(|()| file.sync_all());
    drop(file);
    // Removed whether or not the byte went in, and the first failure is the
    // one reported.
    let removed = std::fs::remove_file(&probe);
    written.and(removed)
}

/// [`prove_writable_blocking`] for a request, off the async threads.
///
/// On a thread of its own and not one of the runtime's blocking pool, for
/// the reason the boot's check gives: a request that gives up on a share
/// that never answers drops this future, not the work, and the runtime
/// waits for its blocking tasks when the process stops. A thread nobody
/// joins ends with the process. It still sits in its system call until the
/// share answers, so this bounds the stop, not what repeated attempts on a
/// dead share hold.
pub(crate) async fn prove_writable(root: &std::path::Path) -> std::io::Result<()> {
    let root = root.to_path_buf();
    let (answer, answered) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("upload-folder-check".to_owned())
        .spawn(move || {
            // Nobody listening is a request that gave up: nothing to say.
            let _ = answer.send(prove_writable_blocking(&root));
        })?;
    // A sender dropped without a word is a check that panicked.
    answered.await.map_err(std::io::Error::other)?
}

impl DomainServices {
    /// Says, at boot, which open libraries cannot take a file.
    ///
    /// A warning and nothing else: the operator opened the library, and a
    /// boot does not undo a setting. It names the library by its id and
    /// never its path, like every other line of the log.
    ///
    /// Off the boot's own path, so that a root on a share that hangs does
    /// not keep the server from listening for the sake of a line in the log.
    pub fn spawn_upload_folder_check(&self) {
        let services = self.clone();
        tokio::spawn(async move { services.warn_of_unwritable_upload_libraries().await });
    }

    async fn warn_of_unwritable_upload_libraries(&self) {
        let open: Vec<(String, String)> = match sqlx::query_as(
            "SELECT id, root_path FROM library WHERE accepts_uploads = 1 ORDER BY id",
        )
        .fetch_all(self.db.pool())
        .await
        {
            Ok(open) => open,
            Err(error) => {
                tracing::warn!(%error, "cannot list the libraries open to uploads");
                return;
            }
        };
        // Each on a thread of its own, and not one of the runtime's: a share
        // that never answers would otherwise keep the libraries after it
        // from being tried, and a blocking task of the runtime cannot be
        // cancelled, so the process would wait for it when it stops. A
        // thread nobody joins ends with the process.
        for (library_id, root) in open {
            let unchecked = library_id.clone();
            let spawned = std::thread::Builder::new()
                .name("upload-folder-check".to_owned())
                .spawn(move || {
                    if let Err(error) = prove_writable_blocking(std::path::Path::new(&root)) {
                        tracing::warn!(
                            %library_id,
                            %error,
                            "this library accepts uploads and its folder cannot be written: \
                             every transfer into it will fail until the account the server \
                             runs as may write at its root and in its .waveflow-managed folder"
                        );
                    }
                });
            if let Err(error) = spawned {
                tracing::warn!(
                    library_id = %unchecked,
                    %error,
                    "cannot start the check of this library's folder"
                );
            }
        }
    }
}
