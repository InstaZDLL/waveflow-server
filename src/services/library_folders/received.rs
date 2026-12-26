//! Filing what a completed scan found, and what a client sent (RFC-036
//! decisions 2 and 3).
//!
//! A file received from a client sits under `.waveflow-managed`, named by its
//! hash: the disk pass has nothing to mirror for it and leaves it out. It is
//! filed by what its tags say instead, where its album already is or, failing
//! that, under `<album artist>/<album>`. Like every filing, nothing on disk is
//! touched, and a track somebody filed is never moved.

use std::collections::HashMap;

use sqlx::Acquire;

use super::disk::{file_unfiled_by_disk, mirrored_name, Tree};
use super::*;

/// Who filed, when the server did: no account asked. The columns are never
/// read back as an account, and the nil identifier is nobody's.
fn the_server() -> String {
    Uuid::nil().to_string()
}

/// What a completed scan owes the filed tree, for a library whose
/// `file_from_disk` is on: the disk pass, then the received tracks.
///
/// In that order, so that a received track finds the folder the scan has
/// just mirrored its album into. One transaction under the writer gate, as
/// the route that files on request. A library with the setting off is left
/// as it is.
pub(crate) async fn file_after_scan(
    db: &crate::storage::database::Database,
    library_id: Uuid,
) -> Result<(), ServiceError> {
    let _writer = db.writer_guard().await;
    let mut tx = db.begin_write(&_writer).await?;
    if !files_from_disk(&mut tx, library_id).await? {
        return Ok(());
    }
    let server = the_server();
    let now = now_ms();
    file_unfiled_by_disk(&mut tx, library_id, &server, now).await?;
    file_received(&mut tx, library_id, None, &server, now).await?;
    tx.commit().await?;
    Ok(())
}

/// Files the tracks a client or a worker has just sent, in the transaction
/// that made them. Nothing for a library with the setting off, or for a
/// track that is not under the managed folder.
///
/// A filing the tree refuses does not undo what it follows: the tracks are
/// made whether or not they could be filed, as a scan keeps its catalogue
/// when its filing fails, and the next scan files what this left in To sort.
/// So it runs in a savepoint, taken back when a write of it is refused by a
/// constraint. Any other error is returned: a full disk or a failed read can
/// make SQLite drop the whole transaction, the savepoint with it, and what
/// the caller wrote next would then land outside of any.
pub(crate) async fn file_received_tracks(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    tracks: &[String],
    now: i64,
) -> Result<(), ServiceError> {
    let mut filing = tx.begin().await?;
    let filed = async {
        if files_from_disk(&mut filing, library_id).await? {
            file_received(&mut filing, library_id, Some(tracks), &the_server(), now).await?;
        }
        Ok::<(), ServiceError>(())
    }
    .await;
    match filed {
        Ok(()) => filing.commit().await?,
        Err(error) if refused_by_a_constraint(&error) => {
            filing.rollback().await?;
            tracing::warn!(%error, library_id = %library_id, "cannot file the tracks just received");
        }
        Err(error) => return Err(error),
    }
    Ok(())
}

/// Whether SQLite refused one statement and kept the transaction: every
/// constraint does, a trigger's included, and their extended codes share the
/// primary one.
fn refused_by_a_constraint(error: &ServiceError) -> bool {
    const SQLITE_CONSTRAINT: u32 = 19;
    let ServiceError::Database(sqlx::Error::Database(refusal)) = error else {
        return false;
    };
    refusal
        .code()
        .and_then(|code| code.parse::<u32>().ok())
        .is_some_and(|code| code & 0xff == SQLITE_CONSTRAINT)
}

async fn files_from_disk(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
) -> Result<bool, sqlx::Error> {
    let on: Option<i64> = sqlx::query_scalar("SELECT file_from_disk FROM library WHERE id=?")
        .bind(library_id.to_string())
        .fetch_optional(&mut **tx)
        .await?;
    Ok(on.is_some_and(|on| on != 0))
}

/// The folders made for an album artist and for its albums, found again or
/// made, with the tree read once and only if something has to be made.
struct TagFolders<'a> {
    library: &'a str,
    filed_by: &'a str,
    now: i64,
    /// `(album artist, album)`, the album empty for the artist's own folder.
    made_for: HashMap<(String, String), String>,
    tree: Option<(Tree, i64)>,
}

impl TagFolders<'_> {
    /// The folder an album's received tracks go to: the one recorded for
    /// it wherever its owner has moved it since, or a new one under its
    /// album artist's, made first if it is missing. `None` when the caps
    /// leave no room, and then nothing is made: an artist's folder is not
    /// left behind for an album that could not have one.
    async fn for_album(
        &mut self,
        tx: &mut Transaction<'_, Sqlite>,
        album_artist: &str,
        album: &str,
    ) -> Result<Option<String>, ServiceError> {
        if let Some(folder) = self.recorded(tx, album_artist, album).await? {
            return Ok(Some(folder));
        }
        let artist = self.recorded(tx, album_artist, "").await?;
        if self.tree.is_none() {
            self.tree = Some(Tree::load(tx, self.library).await?);
        }
        let (_, count) = self.tree.as_ref().expect("the tree was just read");
        let needed = if artist.is_some() { 1 } else { 2 };
        if *count + needed > MAX_FOLDERS_PER_LIBRARY {
            return Ok(None);
        }
        let artist = match artist {
            Some(artist) => artist,
            None => match self.folder(tx, None, album_artist, "").await? {
                Some(artist) => artist,
                None => return Ok(None),
            },
        };
        self.folder(tx, Some(&artist), album_artist, album).await
    }

    /// The folder recorded for that pair, if there is one: asked by its key
    /// and kept, so a commit that files one track reads two rows and not
    /// every folder a library was ever given.
    async fn recorded(
        &mut self,
        tx: &mut Transaction<'_, Sqlite>,
        album_artist: &str,
        album: &str,
    ) -> Result<Option<String>, sqlx::Error> {
        let pair = (album_artist.to_owned(), album.to_owned());
        if let Some(folder) = self.made_for.get(&pair) {
            return Ok(Some(folder.clone()));
        }
        let folder: Option<String> = sqlx::query_scalar(
            "SELECT folder_id FROM library_folder_tag_source \
             WHERE library_id=? AND album_artist=? AND album=?",
        )
        .bind(self.library)
        .bind(album_artist)
        .bind(album)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(folder) = &folder {
            self.made_for.insert(pair, folder.clone());
        }
        Ok(folder)
    }

    /// A new folder for that pair under `parent`, which the caller found
    /// none recorded for; `None` when the library's caps leave no room for
    /// it.
    async fn folder(
        &mut self,
        tx: &mut Transaction<'_, Sqlite>,
        parent: Option<&str>,
        album_artist: &str,
        album: &str,
    ) -> Result<Option<String>, ServiceError> {
        let pair = (album_artist.to_owned(), album.to_owned());
        if self.tree.is_none() {
            self.tree = Some(Tree::load(tx, self.library).await?);
        }
        let (tree, count) = self.tree.as_mut().expect("the tree was just read");
        let parent = parent.map(str::to_owned);
        if *count >= MAX_FOLDERS_PER_LIBRARY || tree.depth(parent.as_deref()) >= MAX_FOLDER_DEPTH {
            return Ok(None);
        }
        let base = mirrored_name(if album.is_empty() {
            album_artist
        } else {
            album
        });
        let (name, key) = tree.free_name(&parent, &base);
        let id = Uuid::new_v4().to_string();
        tree.add(&id, parent.clone(), key.clone());
        *count += 1;
        sqlx::query(
            "INSERT INTO library_folder \
               (id, library_id, parent_id, name, name_key, created_by, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(self.library)
        .bind(&parent)
        .bind(&name)
        .bind(&key)
        .bind(self.filed_by)
        .bind(self.now)
        .bind(self.now)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            "INSERT INTO library_folder_tag_source (folder_id, library_id, album_artist, album) \
             VALUES (?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(self.library)
        .bind(album_artist)
        .bind(album)
        .execute(&mut **tx)
        .await?;
        self.made_for.insert(pair, id.clone());
        Ok(Some(id))
    }
}

/// A received track: its id, its album's, and that album's artist and title.
type Received = (String, Option<String>, Option<String>, Option<String>);

/// Files the unfiled tracks under the managed folder, or those named.
///
/// The first rule that applies (decision 3): where its album already is, if
/// every filed track of that album that is still there is in one folder; else
/// `<album artist>/<album>` at the root of the filed tree; and a track with
/// no album, or whose album names no artist, stays in To sort.
async fn file_received(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    only: Option<&[String]>,
    filed_by: &str,
    now: i64,
) -> Result<(), ServiceError> {
    let library = library_id.to_string();
    let managed = format!("{}/", crate::services::uploads::MANAGED_DIR);
    let prefix = managed.chars().count() as i64;
    let received: Vec<Received> = match only {
        // Each track found by its key: this runs at every commit, under the
        // writer gate, and must not read the library to file one file.
        Some(tracks) => {
            let mut received: Vec<Received> = Vec::with_capacity(tracks.len());
            for track in tracks {
                let row: Option<Received> = sqlx::query_as(
                    "SELECT t.id, t.album_id, a.album_artist_name, a.title \
                     FROM track t LEFT JOIN album a ON a.id=t.album_id \
                     WHERE t.id=? AND t.library_id=? AND t.is_available=1 \
                       AND substr(t.relative_path, 1, ?)=? \
                       AND NOT EXISTS (SELECT 1 FROM track_placement p WHERE p.track_id=t.id)",
                )
                .bind(track)
                .bind(&library)
                .bind(prefix)
                .bind(&managed)
                .fetch_optional(&mut **tx)
                .await?;
                received.extend(row);
            }
            // In the order the scan's pass reads them, not the one the
            // caller listed them in: which album gets the last room under
            // the caps, or a name without a suffix, is then a matter of what
            // was sent and not of how a manifest happened to be written.
            received.sort_by(|a, b| (&a.2, &a.3, &a.1, &a.0).cmp(&(&b.2, &b.3, &b.1, &b.0)));
            received
        }
        // Ordered, so that which track makes a folder, and so the suffix a
        // colliding name gets, does not depend on the order rows come back
        // in.
        None => {
            sqlx::query_as(
                "SELECT t.id, t.album_id, a.album_artist_name, a.title \
                 FROM track t LEFT JOIN album a ON a.id=t.album_id \
                 WHERE t.library_id=? AND t.is_available=1 \
                   AND substr(t.relative_path, 1, ?)=? \
                   AND NOT EXISTS (SELECT 1 FROM track_placement p WHERE p.track_id=t.id) \
                 ORDER BY a.album_artist_name, a.title, t.album_id, t.id",
            )
            .bind(&library)
            .bind(prefix)
            .bind(&managed)
            .fetch_all(&mut **tx)
            .await?
        }
    };
    if received.is_empty() {
        return Ok(());
    }
    let mut folders = TagFolders {
        library: &library,
        filed_by,
        now,
        made_for: HashMap::new(),
        tree: None,
    };
    // Where each album's tracks go, settled by its first track of this run:
    // placing that one cannot change the answer for the next.
    let mut settled: HashMap<String, Option<String>> = HashMap::new();
    for (track, album_id, album_artist, title) in received {
        let (Some(album_id), Some(album_artist), Some(title)) = (album_id, album_artist, title)
        else {
            continue;
        };
        if album_artist.trim().is_empty() {
            continue;
        }
        let folder = match settled.get(&album_id) {
            Some(folder) => folder.clone(),
            None => {
                let filed_in: Vec<String> = sqlx::query_scalar(
                    "SELECT DISTINCT p.folder_id FROM track_placement p \
                     JOIN track o ON o.id=p.track_id \
                     WHERE o.library_id=? AND o.album_id=? AND o.is_available=1 LIMIT 2",
                )
                .bind(&library)
                .bind(&album_id)
                .fetch_all(&mut **tx)
                .await?;
                let folder = if let [one] = filed_in.as_slice() {
                    Some(one.clone())
                } else {
                    folders.for_album(tx, &album_artist, &title).await?
                };
                settled.insert(album_id, folder.clone());
                folder
            }
        };
        let Some(folder) = folder else {
            continue;
        };
        sqlx::query(
            "INSERT INTO track_placement (track_id, library_id, folder_id, placed_by, placed_at) \
             VALUES (?, ?, ?, ?, ?) ON CONFLICT(track_id) DO NOTHING",
        )
        .bind(&track)
        .bind(&library)
        .bind(&folder)
        .bind(filed_by)
        .bind(now)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
