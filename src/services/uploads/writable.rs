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

/// Makes the managed folder under `root` if it is missing, then creates and
/// removes a file in it.
///
/// The root itself is never made: one that is not there is a library whose
/// disk is away, and creating it would put a folder where a mount belongs.
/// The probe carries no audio extension, so a walk that met it would not
/// index it, like a transfer's staging file. It has one name, so a share that
/// lets a file be made and not removed is left with one file, not one for every
/// attempt and every boot.
///
/// **Nothing here follows a link, and nothing is truncated.** A library's
/// folder is where other people put files, and this runs at every boot with
/// the server's own rights: a link parked under the probe's name, or in place
/// of the managed folder, must not aim that write at the database or the
/// instance key. So the managed folder is refused when it is a link, the name
/// is unlinked rather than opened (which removes a link and never its
/// target), and the probe is made with `create_new`, which fails on anything
/// already there, a link included, and so can only ever make an empty file
/// that did not exist.
pub(crate) async fn prove_writable(root: &std::path::Path) -> std::io::Result<()> {
    if !tokio::fs::metadata(root).await?.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotADirectory,
            "the library's root is not a directory",
        ));
    }
    let managed = root.join(MANAGED_DIR);
    match tokio::fs::create_dir(&managed).await {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    // Read without following: a link to a directory is not a directory here.
    if !tokio::fs::symlink_metadata(&managed)
        .await?
        .file_type()
        .is_dir()
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotADirectory,
            "the managed folder is not a directory of its own",
        ));
    }
    let probe = managed.join("write-check.probe");
    remove_probe(&probe).await?;
    tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .await?;
    remove_probe(&probe).await
}

/// Unlinks the probe's name, whatever holds it. Not there is fine: an
/// earlier check left nothing, or another one running now removed it, having
/// proved the same thing.
async fn remove_probe(probe: &std::path::Path) -> std::io::Result<()> {
    match tokio::fs::remove_file(probe).await {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

impl DomainServices {
    /// Says, at boot, which open libraries cannot take a file.
    ///
    /// A warning and nothing else: the operator opened the library, and a
    /// boot does not undo a setting. It names the library by its id and
    /// never its path, like every other line of the log.
    ///
    /// On a task of its own: a root on a share that hangs would otherwise
    /// keep the server from listening, for the sake of a line in the log.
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
        // Each on a task of its own: a root on a share that hangs would
        // otherwise keep the libraries after it from being tried at all.
        for (library_id, root) in open {
            tokio::spawn(async move {
                if let Err(error) = prove_writable(std::path::Path::new(&root)).await {
                    tracing::warn!(
                        %library_id,
                        %error,
                        "this library accepts uploads and its folder cannot be written: \
                         every transfer into it will fail until the account the server \
                         runs as may write at its root"
                    );
                }
            });
        }
    }
}
