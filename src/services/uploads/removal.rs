//! Removing the file of a received track that was deleted (RFC-036
//! decision 8).
//!
//! The track went first, in the transaction that recorded the removal
//! (`managed_file_removal`); the file goes here, and the record with it. A
//! pass may be run by the request that deleted the track, by the upload
//! sweeper, and at boot, any number of times: each record is decided under
//! the writer gate, and one that is gone is nobody's any more.

use super::sweep::LOOK;
use super::*;

/// A record, as a pass read it, with the root its library has now.
struct Recorded {
    library_id: String,
    relative: String,
    root: String,
    current_root: String,
    /// What tells this record from a later one for the same path, made
    /// after the same bytes were received and deleted again.
    generation: String,
}

/// What a file looked like when its bytes were read: its length, its
/// modification time, and where the system keeps one, the time its inode
/// last changed. That last one is what a rewrite in place cannot put back:
/// restoring a file's date is itself a change of its inode.
type Noted = (u64, Option<std::time::SystemTime>, Option<(i64, i64)>);

/// What a file looks like now, to compare with what was [`Noted`].
fn stamp(found: &std::fs::Metadata) -> Noted {
    #[cfg(unix)]
    let changed = {
        use std::os::unix::fs::MetadataExt;
        Some((found.ctime(), found.ctime_nsec()))
    };
    #[cfg(not(unix))]
    let changed = None;
    (found.len(), found.modified().ok(), changed)
}

/// What a recorded path turned out to be, looked at outside the writer gate.
#[derive(Clone)]
enum Inspected {
    /// Nothing can be said now: a disk that is not mounted, or does not
    /// answer. The record stays.
    Keep,
    /// Not a file the server put there. The record goes and nothing is
    /// touched.
    Forget(String),
    /// A plain file that no longer holds the bytes its name says, as long
    /// and as old as this when it was read. The record goes and nothing is
    /// touched.
    Changed { read: String, noted: Noted },
    /// No file under the name, its folder being there.
    Gone,
    /// The file whose deletion was asked, as long and as old as this when
    /// its bytes were read.
    Ours { noted: Noted },
}

impl Inspected {
    /// What the file looked like when its bytes were read, for the two
    /// findings that rest on a read: they hold for as long as it still
    /// looks like that.
    fn noted(&self) -> Option<Noted> {
        match self {
            Self::Ours { noted } | Self::Changed { noted, .. } => Some(*noted),
            Self::Keep | Self::Forget(_) | Self::Gone => None,
        }
    }
}

/// The hash and the extension a managed name is made of: the name the server
/// gives a received file, and no other (`relative_final`).
pub(in crate::services) fn managed_name(relative: &str) -> Option<(&str, &str)> {
    let name = relative.strip_prefix(MANAGED_DIR)?.strip_prefix('/')?;
    let (hash, extension) = name.split_once('.')?;
    let hex = hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    let plain = !extension.is_empty() && extension.bytes().all(|byte| byte.is_ascii_alphanumeric());
    (hex && plain).then_some((hash, extension))
}

/// Looks at a recorded file and reads it, on the blocking pool and outside
/// the gate: no write waits behind this, whatever the disk takes.
///
/// Links are refused at every component the server made, whatever the
/// library's own policy: a file reached through one is not a file the server
/// put there.
fn inspect(root: &std::path::Path, relative: &str, hash: &str) -> Inspected {
    use std::io::ErrorKind::NotFound;
    match std::fs::symlink_metadata(root) {
        // A disk that is not mounted answers for nothing under it.
        Err(_) => return Inspected::Keep,
        Ok(found) if found.file_type().is_symlink() => {
            return Inspected::Forget("the library's root is a link".into())
        }
        Ok(found) if !found.is_dir() => {
            return Inspected::Forget("the library's root is not a folder".into())
        }
        Ok(_) => {}
    }
    match std::fs::symlink_metadata(root.join(MANAGED_DIR)) {
        Err(_) => return Inspected::Keep,
        Ok(found) if found.file_type().is_symlink() || !found.is_dir() => {
            return Inspected::Forget("the managed folder is not a plain folder".into())
        }
        Ok(_) => {}
    }
    let path = root.join(relative);
    let found = match std::fs::symlink_metadata(&path) {
        Err(error) if error.kind() == NotFound => return Inspected::Gone,
        Err(_) => return Inspected::Keep,
        Ok(found) => found,
    };
    if !found.is_file() {
        return Inspected::Forget("the path is not a plain file".into());
    }
    match waveflow_core::scanner::hash_file_full(&path) {
        Ok(read) if read == hash => Inspected::Ours {
            noted: stamp(&found),
        },
        Ok(read) => Inspected::Changed {
            read,
            noted: stamp(&found),
        },
        Err(_) if !path.exists() => Inspected::Gone,
        Err(_) => Inspected::Keep,
    }
}

/// How long a pass waits for one file to be looked at and read. A received
/// file is hashed in seconds, on a share too; one that has not answered by
/// then is on a disk that stopped answering, and the pass goes on to the
/// records behind it.
const INSPECTION: std::time::Duration = std::time::Duration::from_secs(120);

/// How many unlinks may be out at once. A pass takes its records one after
/// the other, so more than one is out only when a disk does not answer;
/// the bound is on what that disk can take from everything else.
const UNLINKS_AT_ONCE: usize = 8;

/// How long what a late read found is kept for a call that never comes.
const KEPT: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// A read in progress, or one that ended after its caller had stopped
/// waiting, with what it found and when.
enum Reading {
    Running,
    Late(Inspected, std::time::Instant),
}

type Readings = std::collections::BTreeMap<(std::path::PathBuf, String), Reading>;

/// The files being read now, by root and path, and those whose read ended
/// after the pass had stopped waiting for it.
///
/// A read given up on still holds its thread until the disk answers: a pass
/// does not start another on the same file behind it, at every tick for as
/// long as the disk is away. And a file that only takes longer than a pass
/// waits is not read from its first byte at every pass, never to be
/// removed: what its read found is kept for the call that follows.
///
/// Kept only when it can be checked: a finding that rests on the file's
/// bytes comes with the length and the date the file had then, and is
/// believed later only if the file still has them, under folders that are
/// still plain folders. That is what a scan trusts to skip a file, and it
/// has a limit of the same kind: where the system keeps no time of an
/// inode's last change, bytes rewritten in place with their length and
/// their date kept are not seen. Anything else a late
/// read found, a file not there, a link, a disk away, is dropped: it costs
/// no read to find out again, and nothing says it is still so.
static READINGS: std::sync::Mutex<Readings> = std::sync::Mutex::new(Readings::new());

fn readings() -> std::sync::MutexGuard<'static, Readings> {
    READINGS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// [`inspect`], waited for [`INSPECTION`] at most. `None` when nothing was
/// learnt in that time, or the file is still being read for an earlier
/// call: not an answer about the file, and not to be taken for one.
async fn inspect_within(
    root: std::path::PathBuf,
    relative: String,
    hash: String,
) -> Option<Inspected> {
    let key = (root.clone(), relative.clone());
    let late = {
        let mut reads = readings();
        // What nobody came back for goes, so the map holds no more than the
        // reads of a day.
        reads.retain(|_, reading| match reading {
            Reading::Running => true,
            Reading::Late(_, at) => at.elapsed() < KEPT,
        });
        match reads.remove(&key) {
            Some(Reading::Running) => {
                reads.insert(key, Reading::Running);
                return None;
            }
            Some(Reading::Late(inspected, at)) => Some((inspected, at)),
            None => None,
        }
    };
    // Believed only if the file is still as it was read; if not, it is read
    // again, now. Kept for the calls after this one too: what follows may
    // refuse for a reason of its own, a session on the name, a scan, and a
    // read of minutes is not thrown away for it.
    if let Some((inspected, at)) = late {
        if matches!(
            look(&root, &relative, inspected.noted()).await,
            Looked::Same
        ) {
            readings()
                .entry(key.clone())
                .or_insert_with(|| Reading::Late(inspected.clone(), at));
            return Some(inspected);
        }
    }
    {
        let mut reads = readings();
        if reads.contains_key(&key) {
            // Another call began a read while this one looked.
            return None;
        }
        reads.insert(key.clone(), Reading::Running);
    }
    let (found, finding) = tokio::sync::oneshot::channel();
    tokio::task::spawn_blocking(move || {
        // A read that ends any other way than below, a panic in what reads
        // the file, must not leave the file marked as being read for good:
        // nothing would ever read it again.
        struct Ended(Option<(std::path::PathBuf, String)>);
        impl Drop for Ended {
            fn drop(&mut self) {
                if let Some(key) = self.0.take() {
                    readings().remove(&key);
                }
            }
        }
        let mut ended = Ended(Some(key.clone()));
        let inspected = inspect(&root, &relative, &hash);
        // Read: the mark is this closure's to settle below, and only there.
        // Left to the guard as well, it would take away the mark of a read
        // another call began once this one had let go of its own.
        ended.0 = None;
        // Handed to the caller if it is still waiting; if it is not, kept
        // for the next one when it can be checked then.
        match found.send(inspected) {
            Ok(()) => {
                readings().remove(&key);
            }
            // Only where the system says when an inode last changed: without
            // that, a file rewritten in place with its length and its date
            // kept would be believed hours later on a read of other bytes.
            // There a late read is dropped, and the file read again.
            Err(inspected) if cfg!(unix) && inspected.noted().is_some() => {
                readings().insert(key, Reading::Late(inspected, std::time::Instant::now()));
            }
            Err(_) => {
                readings().remove(&key);
            }
        }
    });
    match tokio::time::timeout(INSPECTION, finding).await {
        Ok(Ok(inspected)) => Some(inspected),
        Ok(Err(_)) | Err(_) => None,
    }
}

/// Whether a received file is one the server may be asked to delete, as the
/// disk has it now: under no link, and holding the bytes its name says.
/// `None` when the disk did not say, which is not a yes: a disk that is
/// away, a read that did not end in time, one still running for another
/// call, or a file that is no longer what was just found.
pub(in crate::services) async fn deletable_on_disk(
    root: std::path::PathBuf,
    relative: String,
    hash: String,
) -> Option<bool> {
    let inspected = inspect_within(root.clone(), relative.clone(), hash).await?;
    // Looked at once more before a yes: a deletion goes on only on a file
    // that is, now, what the read found, there or not.
    match inspected {
        Inspected::Keep => None,
        Inspected::Forget(_) | Inspected::Changed { .. } => Some(false),
        Inspected::Gone => {
            matches!(look(&root, &relative, None).await, Looked::Gone).then_some(true)
        }
        Inspected::Ours { .. } => matches!(
            look(&root, &relative, inspected.noted()).await,
            Looked::Same
        )
        .then_some(true),
    }
}

/// Whether another library holds a track on this very file. Nothing keeps a
/// library from being rooted inside another's folder, its managed folder
/// included, and the two then index the same file under two paths: what
/// one of them deletes as its duplicate may be the other's only copy.
///
/// Read on the caller's connection, so that it is of one state with what
/// the caller decides. A track of any availability counts, as for the
/// library's own.
pub(in crate::services) async fn held_by_another_library(
    connection: &mut sqlx::SqliteConnection,
    library_id: &str,
    root: &std::path::Path,
    relative: &str,
) -> Result<bool, sqlx::Error> {
    let file = root.join(relative);
    let others: Vec<(String, String)> =
        sqlx::query_as("SELECT id, root_path FROM library WHERE id <> ?")
            .bind(library_id)
            .fetch_all(&mut *connection)
            .await?;
    for (other, other_root) in others {
        let Ok(inside) = file.strip_prefix(&other_root) else {
            continue;
        };
        let theirs = inside
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let held: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM track WHERE library_id = ? AND relative_path = ?")
                .bind(&other)
                .bind(&theirs)
                .fetch_optional(&mut *connection)
                .await?;
        if held.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// What the look under the gate says of a file inspected before it.
enum Looked {
    /// The file noted, unchanged.
    Same,
    /// No file, and the folder it would be in is there.
    Gone,
    /// Anything else: changed since, not answered in time, or a folder that
    /// is not there. Nothing is done on it.
    Unsure,
}

/// The look under the gate, bounded as the sweep's is ([`LOOK`]).
///
/// The root and the managed folder are looked at too, each time: a file
/// found through a folder that has become a link since it was read is not
/// the file that was read, whatever its length and its date.
async fn look(root: &std::path::Path, relative: &str, noted: Option<Noted>) -> Looked {
    let path = root.join(relative);
    let folder = root.join(MANAGED_DIR);
    let looked = tokio::time::timeout(LOOK, async {
        for plain in [root, folder.as_path()] {
            match tokio::fs::symlink_metadata(plain).await {
                Ok(found) if found.is_dir() => {}
                // A link, something else, or a disk that went away.
                _ => return Looked::Unsure,
            }
        }
        match tokio::fs::symlink_metadata(&path).await {
            Ok(found) => match noted {
                Some(noted) if found.is_file() && stamp(&found) == noted => Looked::Same,
                _ => Looked::Unsure,
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // The folder again, after the file: a disk that went away
                // between the two looks answers "not found" for the file
                // too, and that is not a file removed.
                match tokio::fs::symlink_metadata(&folder).await {
                    Ok(found) if found.is_dir() => Looked::Gone,
                    _ => Looked::Unsure,
                }
            }
            Err(_) => Looked::Unsure,
        }
    })
    .await;
    looked.unwrap_or(Looked::Unsure)
}

impl DomainServices {
    /// One pass over every record, or over one library's. Each record in a
    /// task of its own, which a caller that goes away does not take with it:
    /// an unlink given up on still runs to its end, and the gate let go
    /// before that end is the name free for a commit while its deletion is
    /// still to come.
    ///
    /// `only` names one record, for the request that has just made it: it
    /// answers for its own file, and does not wait on every other record of
    /// the library to be read. Answers how many records are left.
    pub(in crate::services) async fn remove_recorded_files(
        &self,
        only: Option<(Uuid, &str)>,
    ) -> Result<usize, ServiceError> {
        let library = only.map(|(id, _)| id.to_string());
        let records = sqlx::query(
            "SELECT r.library_id, r.relative_path, r.root_path, r.generation, \
                    l.root_path AS current_root \
             FROM managed_file_removal r JOIN library l ON l.id = r.library_id \
             WHERE (?1 IS NULL OR r.library_id = ?1) AND (?2 IS NULL OR r.relative_path = ?2) \
             ORDER BY r.created_at, r.relative_path",
        )
        .bind(library.as_deref())
        .bind(only.map(|(_, relative)| relative))
        .fetch_all(self.db.pool())
        .await?;
        let mut left = 0;
        for row in records {
            let record = Recorded {
                library_id: row.try_get("library_id")?,
                relative: row.try_get("relative_path")?,
                root: row.try_get("root_path")?,
                current_root: row.try_get("current_root")?,
                generation: row.try_get("generation")?,
            };
            let services = self.clone();
            let (library_id, relative) = (record.library_id.clone(), record.relative.clone());
            // One record that cannot be decided does not keep the pass from
            // those behind it: it is left, with its reason, and asked again.
            //
            // Waited for as long as a file's read is, and no longer: the
            // unlink runs outside the gate now, on a disk that may never
            // answer, and the task goes on to its end on its own. What it
            // holds then is its own file's removal, not the records behind.
            let task = tokio::spawn(async move { services.remove_recorded_file(record).await });
            let Ok(ended) = tokio::time::timeout(INSPECTION + LOOK + LOOK, task).await else {
                left += 1;
                continue;
            };
            match ended {
                Ok(Ok(true)) => {}
                Ok(Ok(false)) => left += 1,
                Ok(Err(error)) => {
                    tracing::warn!(%error, %library_id, file = %relative, "a recorded file could not be decided");
                    left += 1;
                }
                Err(error) => {
                    tracing::warn!(%error, %library_id, file = %relative, "a recorded file's removal did not run to its end");
                    left += 1;
                }
            }
        }
        Ok(left)
    }

    /// One pass, with what it could not do left to the log: for the sweeper
    /// and the boot, which have nobody to answer. Public so a test can run
    /// the pass the sweeper runs.
    pub async fn remove_recorded_files_now(&self) {
        if let Err(error) = self.remove_recorded_files(None).await {
            tracing::warn!(%error, "could not remove the files of deleted received tracks");
        }
    }

    /// One record, to its end. Answers whether the record is gone.
    async fn remove_recorded_file(&self, record: Recorded) -> Result<bool, ServiceError> {
        let Some((hash, extension)) = managed_name(&record.relative) else {
            // Nothing writes such a record; one that is there names no file
            // of the server's.
            return self
                .forget_removal(&record, "the path is not a managed name")
                .await;
        };
        let (hash, extension) = (hash.to_owned(), extension.to_owned());
        let root = std::path::PathBuf::from(&record.root);
        let file = root.join(&record.relative);
        // Another pass has it, its unlink still out: left to that one.
        if self.is_being_unlinked(&file) {
            return Ok(false);
        }
        // A relative path is never resolved under a root it was not recorded
        // for. Read again under the gate below, which a move takes.
        let noted = if record.current_root != record.root {
            None
        } else {
            // Bounded: a disk that stops answering here holds no gate, but
            // it would hold the pass, the records behind this one, and the
            // sweeper that runs the pass.
            let inspected =
                inspect_within(root.clone(), record.relative.clone(), hash.clone()).await;
            let inspected = inspected.unwrap_or(Inspected::Keep);
            let read_as = inspected.noted();
            match inspected {
                Inspected::Keep => return Ok(false),
                Inspected::Forget(reason) => return self.forget_removal(&record, &reason).await,
                Inspected::Changed { read, .. } => {
                    // Looked at again before the record is given up: bytes
                    // put back since the read are the file to remove, and
                    // the next pass reads them.
                    if !matches!(look(&root, &record.relative, read_as).await, Looked::Same) {
                        return Ok(false);
                    }
                    let reason = format!("the file holds {read}, not the bytes its name says");
                    return self.forget_removal(&record, &reason).await;
                }
                Inspected::Gone => None,
                Inspected::Ours { noted } => Some(noted),
            }
        };

        // A scan may be reading the file now, for a track it has not written
        // yet: the question below would find nobody, and that scan would
        // then write a track for a file that is gone. The record's own
        // library's, since the sweep writes records with no scan lock held;
        // and a library rooted inside this one's folder, or around it. So
        // no library the file is in is being scanned while this decides;
        // one that is leaves the record for the next pass, and holds the
        // path back where it writes. Tried and never waited for, and kept
        // until the gate is let go: a scan that starts after that reads the
        // records first, and leaves the file out.
        let mut scans = Vec::new();
        let mut scanned = std::collections::BTreeSet::new();
        {
            let others: Vec<(String, String)> = sqlx::query_as("SELECT id, root_path FROM library")
                .fetch_all(self.db.pool())
                .await?;
            for (other, other_root) in others {
                // The record's own library is asked only while it is on
                // the root the record was made for: moved since, the file
                // is not in it, and the record is forgotten below.
                if !file.starts_with(&other_root) {
                    continue;
                }
                match self.scanner.try_lock_library(parse_uuid(other.clone())?) {
                    Some(held) => scans.push(held),
                    None => return Ok(false),
                }
                scanned.insert(other);
            }
        }

        // The question, in one hold of the gate. The unlink is not in it.
        let _writer = self.db.writer_guard().await;
        // Entered since this pass looked, by another: left to that one.
        if self.is_being_unlinked(&file) {
            return Ok(false);
        }
        // Each unlink that is out holds a thread of the pool the scans and
        // the hashing of what is received also work on. One disk that
        // answers its looks and then no unlink must not take them all, a
        // file at a time: past a few, the next ones wait for a later pass.
        if self.unlinks_in_flight() >= UNLINKS_AT_ONCE {
            return Ok(false);
        }
        let mut tx = self.db.begin_write(&_writer).await?;
        // The libraries the file is in, read again now that none can be
        // made or moved: one that came since the locks above were taken may
        // be scanning it, unseen. The next pass takes its lock too.
        let now_in: Vec<(String, String)> = sqlx::query_as("SELECT id, root_path FROM library")
            .fetch_all(&mut *tx)
            .await?;
        if now_in
            .iter()
            .any(|(other, other_root)| file.starts_with(other_root) && !scanned.contains(other))
        {
            return Ok(false);
        }
        let standing: Option<String> = sqlx::query_scalar(
            "SELECT l.root_path FROM managed_file_removal r \
             JOIN library l ON l.id = r.library_id \
             WHERE r.library_id = ? AND r.relative_path = ? AND r.root_path = ? \
               AND r.generation = ?",
        )
        .bind(&record.library_id)
        .bind(&record.relative)
        .bind(&record.root)
        .bind(&record.generation)
        .fetch_optional(&mut *tx)
        .await?;
        let Some(current_root) = standing else {
            // Another pass, or the track that took the file, got there
            // first; a record there now is a later one, and not this
            // pass's to decide on what it read for this one.
            return Ok(true);
        };
        let forget = "DELETE FROM managed_file_removal WHERE library_id = ? AND relative_path = ?";
        if current_root != record.root {
            // The library moved: the file stays under the old root, with
            // everything else that was there.
            sqlx::query(forget)
                .bind(&record.library_id)
                .bind(&record.relative)
                .execute(&mut *tx)
                .await?;
            tx.commit().await?;
            return Ok(true);
        }
        // One statement, so the track and the sessions are read in one state
        // of the database, as the sweep reads them for a final name.
        let (tracked, claimed): (bool, bool) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM track WHERE library_id = ?1 AND relative_path = ?2), \
                    EXISTS(SELECT 1 FROM upload_session \
                           WHERE library_id = ?1 AND declared_hash = ?3 AND extension = ?4) \
                    OR EXISTS(SELECT 1 FROM worker_publication_file f \
                              JOIN worker_job j ON j.id = f.job_id \
                              WHERE j.library_id = ?1 AND j.state = 'publishing' \
                                AND f.relative_path = ?2)",
        )
        .bind(&record.library_id)
        .bind(&record.relative)
        .bind(&hash)
        .bind(&extension)
        .fetch_one(&mut *tx)
        .await?;
        // A track of another library on this very file has it for its own
        // too: the deletion refuses that before it records anything, and a
        // library rooted there since is no less that file's holder.
        let tracked = tracked
            || held_by_another_library(&mut tx, &record.library_id, &root, &record.relative)
                .await?;
        if !tracked {
            if claimed {
                // Whoever is there may make a track of the file, or leave
                // it. The next pass asks again.
                return Ok(false);
            }
            match look(&root, &record.relative, noted).await {
                Looked::Gone => {}
                Looked::Unsure => return Ok(false),
                Looked::Same => {
                    // The transaction only read: it is closed here, and
                    // then, still in the hold, the name is entered among
                    // those being unlinked. Nothing that can fail stands
                    // between that and the call to the disk.
                    tx.rollback().await?;
                    let being = self.enter_unlinking(&record.library_id, file.clone());
                    drop(_writer);
                    drop(scans);
                    // No gate, no transaction, no bound, and not given up
                    // on: an unlink abandoned still runs to its end.
                    let turn = self.unlink_turn().await;
                    let unlinked = tokio::fs::remove_file(&file).await;
                    drop(turn);
                    let gone = match unlinked {
                        Ok(()) => true,
                        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
                        Err(error) => {
                            tracing::warn!(
                                %error,
                                library_id = %record.library_id,
                                file = %record.relative,
                                "cannot remove the file of a deleted received track; \
                                 keeping its record so a later pass retries"
                            );
                            false
                        }
                    };
                    // A second hold for the record. Should it fail, the
                    // record stays and the next pass finds no file; the name
                    // leaves the set either way, when `being` goes.
                    let removed = if gone {
                        self.forget_removed(&record).await
                    } else {
                        Ok(())
                    };
                    drop(being);
                    removed?;
                    return Ok(gone);
                }
            }
        }
        // A track at the path has the file for its own; nobody at all, and
        // the file is gone.
        sqlx::query(forget)
            .bind(&record.library_id)
            .bind(&record.relative)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        drop(scans);
        Ok(true)
    }

    /// Removes the record of a file that is gone: this record, by its
    /// generation, in a hold of the gate of its own.
    async fn forget_removed(&self, record: &Recorded) -> Result<(), ServiceError> {
        let _writer = self.db.writer_guard().await;
        sqlx::query(
            "DELETE FROM managed_file_removal \
             WHERE library_id = ? AND relative_path = ? AND root_path = ? AND generation = ?",
        )
        .bind(&record.library_id)
        .bind(&record.relative)
        .bind(&record.root)
        .bind(&record.generation)
        .execute(self.db.pool())
        .await?;
        Ok(())
    }

    /// Drops a record whose path is not a file the server may remove, and
    /// says why. Nothing on disk is touched.
    async fn forget_removal(&self, record: &Recorded, reason: &str) -> Result<bool, ServiceError> {
        tracing::warn!(
            library_id = %record.library_id,
            file = %record.relative,
            reason,
            "not removing the file of a deleted received track"
        );
        let _writer = self.db.writer_guard().await;
        // Not from under another pass whose unlink of this name is out.
        if self.is_being_unlinked(&std::path::Path::new(&record.root).join(&record.relative)) {
            return Ok(false);
        }
        // This record, and not one made since for the same path: the same
        // bytes received and deleted again while this pass was reading.
        sqlx::query(
            "DELETE FROM managed_file_removal \
             WHERE library_id = ? AND relative_path = ? AND root_path = ? AND generation = ?",
        )
        .bind(&record.library_id)
        .bind(&record.relative)
        .bind(&record.root)
        .bind(&record.generation)
        .execute(self.db.pool())
        .await?;
        Ok(true)
    }
}
