//! Which tracks are one track in another form, and which of them stands for
//! it (RFC-036 decisions 4 and 5).
//!
//! Tracks are compared inside a **set**: the available tracks of one library
//! that share a non-null `album_id` and a non-null `track.pid`. Inside a
//! set, groups are drawn by duration, so that a hint naming two recordings of
//! different lengths names two tracks. One track of a group is preferred, and
//! the others carry its id in `track.version_of`; every listing that is
//! browsed leaves those out (decision 6).
//!
//! Both columns are derived. They are drawn again for the sets a change
//! touched, and for a whole library at the end of its scan, at boot and when
//! its measurements are cleared. A track whose fields moved gets an `upsert`
//! in the library's event stream, in the transaction that moved them.

use std::collections::HashSet;

use sqlx::{Sqlite, Transaction};
use uuid::Uuid;

use crate::storage::catalog::{record_library_event, LibraryChange};

/// How far apart two durations may be, in milliseconds, for two files of one
/// set to be the same track. Chosen, not measured (RFC-036, "What is still
/// open").
const SAME_TRACK_WITHIN_MS: i64 = 3_000;

/// One available track of a set, with what the order of decision 5 reads.
#[derive(sqlx::FromRow)]
struct Candidate {
    id: String,
    album_id: String,
    pid: String,
    duration_ms: i64,
    /// Lossless, and not measured as carrying a lossy signal (RFC-016).
    lossless: bool,
    sample_rate: i64,
    bit_depth: i64,
    bitrate: i64,
    /// Under the server's own folder rather than filed by the operator.
    received: bool,
    created_at: i64,
    /// When a manager pinned it, if one did (decision 8).
    version_pinned_at: Option<i64>,
    full_hash: String,
    version_of: Option<String>,
    version_count: i64,
}

/// The candidates of a library, or of one set of it, in the order the groups
/// are drawn in: a set at a time, by duration, then by id.
///
/// Binds the length of the managed prefix and the prefix, then the library;
/// the scoped form binds the album and the hint after it. `$index` names the
/// index the scoped form is read through: left to itself, the planner takes
/// the one on availability and reads the library to draw one set, at every
/// commit and under the writer gate.
macro_rules! candidates {
    ($index:literal, $scope:literal) => {
        concat!(
            "SELECT t.id, t.album_id, t.pid, t.duration_ms, \
                    (",
            waveflow_core::lossless_track_sql!(),
            " AND NOT COALESCE(",
            waveflow_core::probable_fake_lossless_sql!(),
            ", 0)) AS lossless, \
                    COALESCE(t.sample_rate, 0) AS sample_rate, \
                    COALESCE(t.bit_depth, 0) AS bit_depth, \
                    COALESCE(t.bitrate, 0) AS bitrate, \
                    substr(t.relative_path, 1, ?) = ? AS received, \
                    t.created_at, t.version_pinned_at, t.full_hash, t.version_of, \
                    t.version_count \
             FROM track t",
            $index,
            " LEFT JOIN track_quality ta ON ta.track_id = t.id AND ta.full_hash = t.full_hash \
             WHERE t.library_id = ? AND t.is_available = 1 \
               AND t.album_id IS NOT NULL AND t.pid IS NOT NULL",
            $scope,
            " ORDER BY t.album_id, t.pid, t.duration_ms, t.id"
        )
    };
}

/// Draws every set of a library again.
pub(crate) async fn draw_library_versions(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    now: i64,
) -> Result<(), sqlx::Error> {
    let (prefix, length) = managed_prefix();
    let candidates: Vec<Candidate> = sqlx::query_as(candidates!("", ""))
        .bind(length)
        .bind(&prefix)
        .bind(library_id.to_string())
        .fetch_all(&mut **tx)
        .await?;
    settle(tx, library_id, &candidates, now).await?;
    clear_outside_any_set(tx, library_id, now).await
}

/// Draws again the sets these tracks are in, and takes the fields off those
/// of them that are in none: a track that has just arrived, been measured,
/// come back or gone.
pub(crate) async fn draw_versions_of(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    tracks: &[String],
    now: i64,
) -> Result<(), sqlx::Error> {
    let mut sets = Vec::with_capacity(tracks.len());
    for track in tracks {
        sets.extend(set_of(tx, track).await?);
    }
    draw_sets(tx, library_id, &sets, now).await?;
    // Only these tracks can have left every set by what the caller did; the
    // library is swept when the library is drawn.
    for track in tracks {
        let cleared: Option<(String, bool)> = sqlx::query_as(
            "UPDATE track SET version_of = NULL, version_count = 1 \
             WHERE id = ? AND library_id = ? AND (version_of IS NOT NULL OR version_count <> 1) \
               AND NOT (is_available = 1 AND album_id IS NOT NULL AND pid IS NOT NULL) \
             RETURNING full_hash, is_available",
        )
        .bind(track)
        .bind(library_id.to_string())
        .fetch_optional(&mut **tx)
        .await?;
        if let Some((full_hash, true)) = cleared {
            announce(tx, library_id, track, &full_hash, now).await?;
        }
    }
    Ok(())
}

/// As [`draw_versions_of`], for tracks whose libraries the caller does not
/// hold: each is read with its track.
pub(crate) async fn draw_versions_wherever(
    tx: &mut Transaction<'_, Sqlite>,
    tracks: &[String],
    now: i64,
) -> Result<(), sqlx::Error> {
    let mut by_library: std::collections::BTreeMap<Uuid, Vec<String>> = Default::default();
    for track in tracks {
        let library: Option<String> =
            sqlx::query_scalar("SELECT library_id FROM track WHERE id = ?")
                .bind(track)
                .fetch_optional(&mut **tx)
                .await?;
        if let Some(library) = library.and_then(|library| Uuid::parse_str(&library).ok()) {
            by_library.entry(library).or_default().push(track.clone());
        }
    }
    for (library, tracks) in by_library {
        draw_versions_of(tx, library, &tracks, now).await?;
    }
    Ok(())
}

/// The set a track is in, or would be in were it available: what a caller
/// reads before a change that may move the track out of it, to have that set
/// drawn again afterwards.
pub(crate) async fn set_of(
    tx: &mut Transaction<'_, Sqlite>,
    track: &str,
) -> Result<Option<(String, String)>, sqlx::Error> {
    let set: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT album_id, pid FROM track WHERE id = ?")
            .bind(track)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(set.and_then(|(album, pid)| album.zip(pid)))
}

/// Draws the named sets of a library again, each once. The tracks of those
/// sets only: one that has left every set is the caller's to name to
/// [`draw_versions_of`].
pub(crate) async fn draw_sets(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    sets: &[(String, String)],
    now: i64,
) -> Result<(), sqlx::Error> {
    let (prefix, length) = managed_prefix();
    let mut drawn = HashSet::new();
    for (album, pid) in sets {
        if !drawn.insert((album, pid)) {
            continue;
        }
        let candidates: Vec<Candidate> = sqlx::query_as(candidates!(
            " INDEXED BY track_library_pid_idx",
            " AND t.album_id = ? AND t.pid = ?"
        ))
        .bind(length)
        .bind(&prefix)
        .bind(library_id.to_string())
        .bind(album)
        .bind(pid)
        .fetch_all(&mut **tx)
        .await?;
        settle(tx, library_id, &candidates, now).await?;
    }
    Ok(())
}

fn managed_prefix() -> (String, i64) {
    let prefix = format!("{}/", crate::services::uploads::MANAGED_DIR);
    let length = prefix.chars().count() as i64;
    (prefix, length)
}

/// Writes what the candidates' groups say, for the tracks it changes.
async fn settle(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    candidates: &[Candidate],
    now: i64,
) -> Result<(), sqlx::Error> {
    for group in groups(candidates) {
        let preferred = preferred(group);
        let count = group.len() as i64;
        for candidate in group {
            let version_of = (candidate.id != preferred.id).then_some(preferred.id.as_str());
            if candidate.version_of.as_deref() == version_of && candidate.version_count == count {
                continue;
            }
            // `updated_at` is left as it is: the scan reads it as evidence
            // that a file no scan has stamped arrived after its walk began,
            // and a rank that moved is no arrival.
            sqlx::query("UPDATE track SET version_of = ?, version_count = ? WHERE id = ?")
                .bind(version_of)
                .bind(count)
                .bind(&candidate.id)
                .execute(&mut **tx)
                .await?;
            announce(tx, library_id, &candidate.id, &candidate.full_hash, now).await?;
        }
    }
    Ok(())
}

/// The groups of candidates ordered as [`candidates!`] orders them.
///
/// The first of a set opens a group; each next one joins the group being
/// filled if its duration is within [`SAME_TRACK_WITHIN_MS`] of that group's
/// shortest, and opens a new one otherwise. So no group spans more than
/// that, and what the groups are depends on the set, never on the order its
/// files arrived in.
fn groups(candidates: &[Candidate]) -> Vec<&[Candidate]> {
    let mut groups = Vec::new();
    let mut start = 0;
    for (index, candidate) in candidates.iter().enumerate() {
        let first = &candidates[start];
        let joins = candidate.album_id == first.album_id
            && candidate.pid == first.pid
            && candidate.duration_ms - first.duration_ms <= SAME_TRACK_WITHIN_MS;
        if !joins {
            groups.push(&candidates[start..index]);
            start = index;
        }
    }
    if start < candidates.len() {
        groups.push(&candidates[start..]);
    }
    groups
}

/// The version that stands for a group, by the first difference in the order
/// of decision 5: a manager's pin, then what the file is.
///
/// The last rule is what keeps a group from flipping: an arrival of equal
/// quality never takes the place of the track people already play.
fn preferred(group: &[Candidate]) -> &Candidate {
    group
        .iter()
        .min_by_key(|candidate| {
            let quality = if candidate.lossless {
                (candidate.sample_rate, candidate.bit_depth)
            } else {
                (candidate.bitrate, 0)
            };
            (
                // A pin before everything, and of two the one made last.
                std::cmp::Reverse(candidate.version_pinned_at),
                !candidate.lossless,
                std::cmp::Reverse(quality),
                candidate.received,
                candidate.created_at,
                candidate.id.as_str(),
            )
        })
        .expect("a group holds at least the track that opened it")
}

/// Takes the fields off the tracks that carry them while being in no set:
/// one that went missing, or lost its album or its hint. Only a track that
/// is still there is announced; one that went missing already was.
async fn clear_outside_any_set(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    now: i64,
) -> Result<(), sqlx::Error> {
    let cleared: Vec<(String, String, bool)> = sqlx::query_as(
        "UPDATE track SET version_of = NULL, version_count = 1 \
         WHERE library_id = ? AND (version_of IS NOT NULL OR version_count <> 1) \
           AND NOT (is_available = 1 AND album_id IS NOT NULL AND pid IS NOT NULL) \
         RETURNING id, full_hash, is_available",
    )
    .bind(library_id.to_string())
    .fetch_all(&mut **tx)
    .await?;
    for (track, full_hash, available) in cleared {
        if available {
            announce(tx, library_id, &track, &full_hash, now).await?;
        }
    }
    Ok(())
}

/// A client that keeps a mirror reads the track again and learns both
/// fields; it is not asked to work the groups out.
async fn announce(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    track: &str,
    full_hash: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    let entity_id = Uuid::parse_str(track).map_err(|error| sqlx::Error::Decode(error.into()))?;
    record_library_event(
        tx,
        LibraryChange {
            library_id,
            entity_type: "track",
            entity_id,
            action: "upsert",
            payload: serde_json::json!({ "full_hash": full_hash }),
            changed_at: now,
            // What the server derived is nobody's own echo.
            origin_device_id: None,
        },
    )
    .await
}

/// Draws one library again in a transaction of its own, under the writer
/// gate: what a completed scan owes the versions, once availability, albums
/// and hints are settled.
pub(crate) async fn draw_library_versions_now(
    db: &crate::storage::database::Database,
    library_id: Uuid,
) -> Result<(), sqlx::Error> {
    let _writer = db.writer_guard().await;
    let mut tx = db.begin_write(&_writer).await?;
    draw_library_versions(&mut tx, library_id, crate::auth::authentication::now_ms()).await?;
    tx.commit().await
}

/// Draws every library again, one transaction each.
///
/// At boot, after the measurements another analyser or FFmpeg build made are
/// dropped and after a changed track spec has cleared its hints: both move
/// what the order reads, and neither says which libraries it touched. It is
/// also what fills the columns on the first boot that has them. A library
/// whose fields already say what its sets say is read and left as it is.
pub(crate) async fn draw_every_library_versions(
    db: &crate::storage::database::Database,
) -> Result<(), sqlx::Error> {
    let libraries: Vec<String> = sqlx::query_scalar("SELECT id FROM library ORDER BY id")
        .fetch_all(db.pool())
        .await?;
    for library in libraries {
        let Ok(library) = Uuid::parse_str(&library) else {
            continue;
        };
        draw_library_versions_now(db, library).await?;
    }
    Ok(())
}
