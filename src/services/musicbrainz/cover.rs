//! The cover a matched release gives an album that has none (RFC-032
//! decision 7), from the Cover Art Archive.
//!
//! It is asked for apart from the match, as the credits of an album applied
//! before they were kept are: the decision is not weighed again, and a cover
//! that could not be fetched is asked for at a later pass without anything
//! else being read. What is fetched is a fill like the others (decision 6):
//! kept beside the album, shown while the files give no cover, and taken back
//! with the rest.

use super::album::Album;
use super::pass::{read_enrolled, Recorded, Turn, TurnError};
use super::*;
use crate::remote::portrait;
use crate::storage::catalog::{record_library_event, settle_album_cover, LibraryChange};

/// What the artwork store says of where such an image came from.
const SOURCE: &str = "coverartarchive";

/// An applied album is owed a cover while its release has not answered for
/// one and the album shows none of its own: none at all, or the one an
/// earlier answer gave it, which another release may not give. `record` puts
/// the answer back to nothing each time the decision is written, so an album
/// matched with another release is asked again.
macro_rules! owed {
    () => {
        "d.state = 'applied' AND d.release_id IS NOT NULL \
           AND (d.cover_state IS NULL OR d.cover_state = 'wanted') \
           AND (al.artwork_hash IS NULL OR COALESCE(f.artwork_in_catalog, 0) = 1)"
    };
}

/// The albums of a library that are owed a cover.
pub(super) async fn owed_in(
    connection: &mut SqliteConnection,
    library_id: &str,
) -> Result<HashSet<String>, sqlx::Error> {
    let ids: Vec<String> = sqlx::query_scalar(concat!(
        "SELECT d.album_id FROM musicbrainz_album_decision d \
         JOIN album al ON al.id = d.album_id \
         LEFT JOIN musicbrainz_album_fill f ON f.album_id = d.album_id \
         WHERE d.library_id = ? AND ",
        owed!()
    ))
    .bind(library_id)
    .fetch_all(connection)
    .await?;
    Ok(ids.into_iter().collect())
}

/// The release an album is owed a cover from, and its release group.
async fn owed(
    connection: &mut SqliteConnection,
    album_id: &str,
) -> Result<Option<(String, Option<String>)>, sqlx::Error> {
    sqlx::query_as(concat!(
        "SELECT d.release_id, d.release_group_id FROM musicbrainz_album_decision d \
         JOIN album al ON al.id = d.album_id \
         LEFT JOIN musicbrainz_album_fill f ON f.album_id = d.album_id \
         WHERE d.album_id = ? AND ",
        owed!()
    ))
    .bind(album_id)
    .fetch_optional(connection)
    .await
}

/// Tells whoever mirrors the library that the album's tracks with no cover
/// of their own read differently: a song shows the cover a match gave its
/// album (`song_select!`), so it changes with it.
pub(super) async fn announce_uncovered_tracks(
    tx: &mut Transaction<'_, Sqlite>,
    library: Uuid,
    album_id: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    let tracks: Vec<String> = sqlx::query_scalar(
        "SELECT id FROM track WHERE album_id = ? AND artwork_hash IS NULL AND is_available = 1",
    )
    .bind(album_id)
    .fetch_all(&mut **tx)
    .await?;
    for track in tracks {
        let track =
            Uuid::parse_str(&track).map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        credits::announce(tx, library, track, now).await?;
    }
    Ok(())
}

async fn answered(
    tx: &mut Transaction<'_, Sqlite>,
    album_id: &str,
    state: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE musicbrainz_album_decision SET cover_state = ? WHERE album_id = ?")
        .bind(state)
        .bind(album_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

impl DomainServices {
    /// Has the albums whose fetched cover is one of `hashes` asked for it
    /// again: the artwork sweep found those rows naming files the store does
    /// not hold. A file can go after its row is written — the sweep removes
    /// one nothing names, and may have judged this one before it was taken up
    /// again — and `fetched` would otherwise stand for good over an image
    /// nobody can read. The next pass fetches it and writes the file back.
    pub(crate) async fn owe_lost_covers(&self, hashes: &[String]) -> Result<(), ServiceError> {
        if hashes.is_empty() {
            return Ok(());
        }
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        let owed = sqlx::query(
            "UPDATE musicbrainz_album_decision SET cover_state = NULL \
             WHERE cover_state = 'fetched' AND album_id IN \
               (SELECT album_id FROM musicbrainz_album_fill \
                WHERE artwork_hash IN (SELECT value FROM json_each(?)))",
        )
        .bind(serde_json::json!(hashes).to_string())
        .execute(&mut *tx)
        .await?
        .rows_affected();
        tx.commit().await?;
        if owed > 0 && self.enrichment_engine.0.fields.covers {
            self.enrichment_engine.ask();
        }
        Ok(())
    }

    /// An album's turn when nothing else is due of it: its cover, if it is
    /// owed one and the operator left `covers` among the fields. `asking` is
    /// the pass's: false once the archive has failed too often in it.
    ///
    /// Every failure of the database here is [`TurnError::Database`], never
    /// `Unwritten`: that one says MusicBrainz answered, and it was not asked.
    pub(super) async fn cover_turn(
        &self,
        album: &Album,
        recorded: Option<Recorded>,
        left: u64,
        asking: bool,
    ) -> Result<Turn, TurnError> {
        if !self.enrichment_engine.0.fields.covers {
            return Ok(Turn::Settled);
        }
        let asked = {
            let mut connection = self.db.pool().acquire().await?;
            owed(&mut connection, &album.id).await?
        };
        let Some((release, group)) = asked else {
            return Ok(Turn::Settled);
        };
        if !asking {
            return Ok(Turn::CoverSkipped);
        }
        if *self.scanner.scans_in_flight().borrow() > 0 {
            return Ok(Turn::Held);
        }
        // Asked with nothing held. The file is written before the gate is
        // taken, as every image is: a row never names bytes that are not
        // there, and bytes nothing names are the sweep's to collect.
        let fetched = match self
            .musicbrainz()
            .front_cover(&release, group.as_deref())
            .await
        {
            Ok(Some(cover)) => match portrait::store(&self.artwork_dir, &cover).await {
                Ok(()) => Ok(Some(cover)),
                Err(error) => {
                    tracing::warn!(album_id = album.id, %error, "a cover was not stored");
                    Err(())
                }
            },
            Ok(None) => Ok(None),
            Err(_) => Err(()),
        };
        let writer = self.db.writer_guard().await;
        let mut tx = self
            .db
            .begin_write(&writer)
            .await
            .map_err(TurnError::Database)?;
        let unmoved = !self.enrichment_engine.left_since(&album.library_id, left)
            && read_enrolled(&mut tx, &album.id)
                .await
                .map_err(TurnError::Database)?
                .is_some_and(|(now, then)| now.signature == album.signature && then == recorded)
            && owed(&mut tx, &album.id)
                .await
                .map_err(TurnError::Database)?
                == Some((release, group));
        if !unmoved {
            return Ok(Turn::CoverDropped(fetched.is_ok()));
        }
        let turn = self
            .record_cover(&mut tx, album, &fetched)
            .await
            .map_err(TurnError::Database)?;
        tx.commit().await.map_err(TurnError::Database)?;
        // Once more, now that a row names it. The sweep removes a file nothing
        // names, and one that judged this file before it was taken up again
        // may have removed it since: from here on every sweep finds it named.
        // A sweep that judged it before the first store and removes it after
        // this one, or a failure here, leaves a row with no file: the next
        // sweep finds it and has the cover asked for again.
        if let Ok(Some(cover)) = &fetched {
            if let Err(error) = portrait::store(&self.artwork_dir, cover).await {
                tracing::warn!(album_id = album.id, %error, "a cover was not stored again");
            }
        }
        Ok(turn)
    }

    async fn record_cover(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        album: &Album,
        fetched: &Result<Option<portrait::Portrait>, ()>,
    ) -> Result<Turn, sqlx::Error> {
        let now = now_ms();
        let library = Uuid::parse_str(&album.library_id)
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        let (state, hash, turn) = match &fetched {
            Ok(Some(cover)) => ("fetched", Some(cover.hash.as_str()), Turn::Covered),
            Ok(None) => ("none", None, Turn::Coverless),
            // Nothing is taken from the album: the archive did not say.
            Err(()) => {
                answered(tx, &album.id, "wanted").await?;
                return Ok(Turn::CoverOwed);
            }
        };
        if let Ok(Some(cover)) = &fetched {
            sqlx::query(
                "INSERT INTO artwork (hash, format, source, byte_size, created_at) \
                 VALUES (?, ?, ?, ?, ?) ON CONFLICT (hash) DO NOTHING",
            )
            .bind(&cover.hash)
            .bind(cover.format)
            .bind(SOURCE)
            .bind(i64::try_from(cover.bytes.len()).unwrap_or(i64::MAX))
            .bind(now)
            .execute(&mut **tx)
            .await?;
        }
        // With no cover to give, the one an earlier release gave goes.
        let moved = settle_album_cover(tx, library, &album.id, hash, now).await?;
        answered(tx, &album.id, state).await?;
        if moved {
            announce_uncovered_tracks(tx, library, &album.id, now).await?;
            record_library_event(
                tx,
                LibraryChange {
                    library_id: library,
                    entity_type: "album",
                    entity_id: Uuid::parse_str(&album.id)
                        .map_err(|error| sqlx::Error::Decode(Box::new(error)))?,
                    action: "upsert",
                    payload: serde_json::json!({}),
                    changed_at: now,
                    // What the server derived is nobody's own echo.
                    origin_device_id: None,
                },
            )
            .await?;
        }
        Ok(turn)
    }
}
