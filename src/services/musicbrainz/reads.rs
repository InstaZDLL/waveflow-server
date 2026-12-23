//! What a library's owner and managers are shown of the enrichment, and what
//! they ask of it as a whole: enrolling the library, and a pass (RFC-032
//! decisions 2, 9 and 10). Anyone else gets the `404` of a foreign library.

use super::album::load_albums;
use super::*;

/// A stored state. The table's own check allows no other.
pub(super) fn decision_state(
    row: &sqlx::sqlite::SqliteRow,
) -> Result<AlbumDecisionState, sqlx::Error> {
    let state: String = row.try_get("state")?;
    AlbumDecisionState::parse(&state)
        .ok_or_else(|| sqlx::Error::Decode(format!("unknown album decision {state:?}").into()))
}

impl DomainServices {
    /// The credits MusicBrainz gave a track, in its order, for an account
    /// that is a member of the track's library; none for any other, and none
    /// of a track whose file is away, as nothing else of it is read.
    ///
    /// They are read whatever the switch or the library's enrolment say now:
    /// what a match gave stays until someone takes it back (decision 6).
    pub async fn track_musicbrainz_credits(
        &self,
        user_id: Uuid,
        track_id: Uuid,
    ) -> Result<Vec<MusicBrainzCredit>, ServiceError> {
        let rows: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
            "SELECT c.role, c.name, c.detail, c.artist_mbid FROM musicbrainz_track_credit c \
             JOIN track t ON t.id = c.track_id AND t.is_available = 1 \
             JOIN library_member m ON m.library_id = t.library_id \
             WHERE m.user_id = ? AND c.track_id = ? ORDER BY c.position",
        )
        .bind(user_id.to_string())
        .bind(track_id.to_string())
        .fetch_all(self.db.pool())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(role, name, detail, artist_mbid)| MusicBrainzCredit {
                role,
                name,
                detail: Some(detail).filter(|detail| !detail.is_empty()),
                artist_mbid,
            })
            .collect())
    }

    /// The release an applied decision gave an album, for an account that is
    /// a member of the album's library; none for any other, and none of an
    /// album whose files are all away, as nothing else of it is read.
    ///
    /// Only an applied decision speaks: a release that waits for a manager, or
    /// one that was refused or undone, is nobody's answer yet. Like the
    /// credits, it is read whatever the switch or the library's enrolment say
    /// now.
    pub async fn album_applied_release(
        &self,
        user_id: Uuid,
        album_id: Uuid,
    ) -> Result<Option<String>, ServiceError> {
        Ok(sqlx::query_scalar(
            "SELECT d.release_id FROM musicbrainz_album_decision d \
             JOIN library_member m ON m.library_id = d.library_id \
             WHERE m.user_id = ? AND d.album_id = ? AND d.state = 'applied' \
               AND EXISTS (SELECT 1 FROM track t \
                 WHERE t.album_id = d.album_id AND t.is_available = 1)",
        )
        .bind(user_id.to_string())
        .bind(album_id.to_string())
        .fetch_optional(self.db.pool())
        .await?
        .flatten())
    }

    /// Where the enrichment stands for a library.
    pub async fn enrichment_status(
        &self,
        user_id: Uuid,
        library_id: Uuid,
    ) -> Result<EnrichmentStatus, ServiceError> {
        let now = self.enrichment_engine.now();
        let mut tx = self.db.pool().begin().await?;
        curated_library(&mut tx, user_id, library_id).await?;
        self.enrichment_status_in(&mut tx, library_id, now).await
    }

    pub(super) async fn enrichment_status_in(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        library_id: Uuid,
        EngineNow { queued, pass }: EngineNow,
    ) -> Result<EnrichmentStatus, ServiceError> {
        let enabled: bool = sqlx::query_scalar("SELECT enrich FROM library WHERE id = ?")
            .bind(library_id.to_string())
            .fetch_optional(&mut **tx)
            .await?
            .ok_or(ServiceError::NotFound)?;
        let rows: Vec<(Option<String>, i64, i64, Option<i64>)> = sqlx::query_as(
            "SELECT d.state, COUNT(*), COUNT(d.accept_asked_by), MAX(d.updated_at) FROM album al \
             LEFT JOIN musicbrainz_album_decision d ON d.album_id = al.id \
             WHERE al.library_id = ? AND EXISTS (SELECT 1 FROM track t \
               WHERE t.album_id = al.id AND t.is_available = 1) \
             GROUP BY d.state",
        )
        .bind(library_id.to_string())
        .fetch_all(&mut **tx)
        .await?;
        let mut albums = EnrichmentAlbumCounts::default();
        for (state, count, accepting, changed_at) in rows {
            albums.total += count;
            albums.accepting += accepting;
            let state = state.as_deref().and_then(AlbumDecisionState::parse);
            if state == Some(AlbumDecisionState::Confident) {
                albums.confident_as_of = changed_at;
            }
            *match state {
                None => &mut albums.undecided,
                Some(AlbumDecisionState::Applied) => &mut albums.applied,
                Some(AlbumDecisionState::Confident) => &mut albums.confident,
                Some(AlbumDecisionState::Pending) => &mut albums.pending,
                Some(AlbumDecisionState::Rejected) => &mut albums.rejected,
                Some(AlbumDecisionState::NoMatch) => &mut albums.no_match,
            } = count;
        }
        let engine = &self.enrichment_engine;
        let fields = engine.0.fields;
        Ok(EnrichmentStatus {
            available: engine.0.available,
            enabled,
            fields: [
                (fields.genres, "genres"),
                (fields.dates, "dates"),
                (fields.covers, "covers"),
                (fields.credits, "credits"),
            ]
            .into_iter()
            .filter_map(|(on, name)| on.then_some(name))
            .collect(),
            auto_apply: engine.0.auto_apply,
            running: pass.started_at.is_some(),
            queued,
            pass_started_at: pass.started_at,
            unreachable: pass.unreachable,
            albums,
            artists: artist_review::artist_counts(tx, library_id).await?,
        })
    }

    /// Enrols a library, or takes it out. Enrolling is refused while the
    /// operator's switch is off; leaving never is, since it withdraws a
    /// consent. Leaving keeps what was recorded, and nothing more is asked
    /// about the library from the next album on.
    ///
    /// Carried through whoever asked stays or not. A caller gone while the
    /// change is being committed would otherwise leave it written with the
    /// pass told nothing: of the consent withdrawn, or of the albums to take.
    pub async fn set_library_enrichment(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        enabled: bool,
    ) -> Result<EnrichmentStatus, ServiceError> {
        let services = self.clone();
        tokio::spawn(async move {
            services
                .set_library_enrichment_now(user_id, library_id, enabled)
                .await
        })
        .await
        .map_err(|_| ServiceError::Unavailable)?
    }

    async fn set_library_enrichment_now(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        enabled: bool,
    ) -> Result<EnrichmentStatus, ServiceError> {
        let (mut status, enrolled) = {
            let writer = self.db.writer_guard().await;
            let mut tx = self.db.begin_write(&writer).await?;
            curated_library(&mut tx, user_id, library_id).await?;
            if enabled && !self.enrichment_engine.0.available {
                return Err(ServiceError::Conflict);
            }
            let changed = sqlx::query(
                "UPDATE library SET enrich = ?, updated_at = ? WHERE id = ? AND enrich <> ?",
            )
            .bind(enabled)
            .bind(now_ms())
            .bind(library_id.to_string())
            .bind(enabled)
            .execute(&mut *tx)
            .await?
            .rows_affected()
                > 0;
            if changed && !enabled {
                // Applying them would ask: what was accepted goes with the
                // consent, and does not come back with it.
                sqlx::query(
                    "UPDATE musicbrainz_album_decision SET accept_asked_by = NULL, \
                       accept_asked_at = NULL WHERE library_id = ? AND accept_asked_by IS NOT NULL",
                )
                .bind(library_id.to_string())
                .execute(&mut *tx)
                .await?;
            }
            if changed {
                library_lifecycle::audit(
                    &mut tx,
                    Some(user_id),
                    "library.enrichment_set",
                    library_id,
                    serde_json::json!({ "enabled": enabled }),
                )
                .await?;
            }
            // Under the gate, no pass writes between the two.
            let now = self.enrichment_engine.now();
            let status = self.enrichment_status_in(&mut tx, library_id, now).await?;
            tx.commit().await?;
            if changed && !enabled {
                self.enrichment_engine.library_left(&library_id.to_string());
            }
            (status, changed && enabled)
        };
        if enrolled {
            self.ask_for_pass(&mut status);
        }
        Ok(status)
    }

    /// Wakes the pass, and says so in a status read before it was.
    pub(super) fn ask_for_pass(&self, status: &mut EnrichmentStatus) {
        self.enrichment_engine.ask();
        status.queued = true;
    }

    /// Asks for a pass. Refused while nothing would be asked about this
    /// library: the operator's switch or the library's own is off.
    pub async fn request_enrichment_pass(
        &self,
        user_id: Uuid,
        library_id: Uuid,
    ) -> Result<(), ServiceError> {
        let status = self.enrichment_status(user_id, library_id).await?;
        if !status.available || !status.enabled {
            return Err(ServiceError::Conflict);
        }
        self.enrichment_engine.ask();
        Ok(())
    }

    /// One page of a library's decisions, the most recent first.
    pub async fn enrichment_albums(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        state: Option<AlbumDecisionState>,
        page: BrowsePage,
    ) -> Result<Vec<EnrichmentAlbum>, ServiceError> {
        let mut tx = self.db.pool().begin().await?;
        curated_library(&mut tx, user_id, library_id).await?;
        enrichment_albums_in(&mut tx, library_id, None, state, page).await
    }
}

/// One page of a library's decisions, or the one on `album_id`, for a caller
/// already let in. A page leaves out the albums whose files are all away, as
/// every list does; one asked for by name is answered all the same, since it can
/// be undone.
pub(super) async fn enrichment_albums_in(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    album_id: Option<&str>,
    state: Option<AlbumDecisionState>,
    page: BrowsePage,
) -> Result<Vec<EnrichmentAlbum>, ServiceError> {
    let state = state.map(AlbumDecisionState::as_str);
    let rows = sqlx::query(
        "SELECT d.*, al.title, COALESCE(al.album_artist_name, ar.name) AS artist, al.year, \
               al.artwork_hash, \
               (SELECT COUNT(*) FROM track t WHERE t.album_id = al.id AND t.is_available = 1) \
                 AS track_count, \
               (SELECT COUNT(*) FROM musicbrainz_track_match tm JOIN track t ON t.id = tm.track_id \
                 WHERE tm.album_id = al.id AND t.album_id = al.id AND t.is_available = 1) \
                 AS paired_tracks, \
               (EXISTS (SELECT 1 FROM musicbrainz_album_fill f WHERE f.album_id = al.id) \
                 OR EXISTS (SELECT 1 FROM musicbrainz_track_fill f JOIN track t \
                   ON t.id = f.track_id WHERE t.album_id = al.id) \
                 OR EXISTS (SELECT 1 FROM musicbrainz_track_credit c JOIN track t \
                   ON t.id = c.track_id WHERE t.album_id = al.id)) AS filled, \
               EXISTS (SELECT 1 FROM musicbrainz_track_credit c JOIN track t \
                 ON t.id = c.track_id WHERE t.album_id = al.id AND t.is_available = 1 \
                 AND c.release_id IS d.release_id) AS credited \
             FROM musicbrainz_album_decision d JOIN album al ON al.id = d.album_id \
             LEFT JOIN artist ar ON ar.id = al.album_artist_id \
             WHERE d.library_id = ? AND (? IS NULL OR d.state = ?) \
               AND (? IS NULL OR d.album_id = ?) \
               AND (? IS NOT NULL OR EXISTS (SELECT 1 FROM track t \
               WHERE t.album_id = al.id AND t.is_available = 1)) \
             ORDER BY d.updated_at DESC, d.album_id LIMIT ? OFFSET ?",
    )
    .bind(library_id.to_string())
    .bind(state)
    .bind(state)
    .bind(album_id)
    .bind(album_id)
    .bind(album_id)
    .bind(page.limit)
    .bind(page.offset)
    .fetch_all(&mut **tx)
    .await?;
    let ids = rows
        .iter()
        .map(|row| row.try_get("album_id"))
        .collect::<Result<Vec<String>, _>>()?;
    let now: HashMap<String, String> = load_albums(tx, &ids)
        .await?
        .into_iter()
        .map(|album| (album.id, album.signature))
        .collect();
    rows.iter()
        .map(|row| enriched_album_from_row(row, &now))
        .collect()
}

/// `signatures` is what each album reads as now.
fn enriched_album_from_row(
    row: &sqlx::sqlite::SqliteRow,
    signatures: &HashMap<String, String>,
) -> Result<EnrichmentAlbum, ServiceError> {
    let id: String = row.try_get("album_id")?;
    let compared: String = row.try_get("signature")?;
    let release = match row.try_get::<Option<String>, _>("release_id")? {
        None => None,
        Some(id) => Some(EnrichmentRelease {
            id,
            release_group_id: row.try_get("release_group_id")?,
            title: row.try_get("release_title")?,
            artist: row.try_get("release_credit")?,
            track_count: row.try_get("release_track_count")?,
            date: row.try_get("release_date")?,
            country: row.try_get("release_country")?,
            original_release_date: row.try_get("original_release_date")?,
            genres: row
                .try_get::<Option<String>, _>("release_genres_json")?
                .map(|genres| serde_json::from_str(&genres))
                .transpose()
                .map_err(|error| sqlx::Error::Decode(Box::new(error)))?
                .unwrap_or_default(),
            credited_tracks: row.try_get("release_credited_tracks")?,
        }),
    };
    Ok(EnrichmentAlbum {
        outdated: signatures.get(&id) != Some(&compared),
        album_id: parse_uuid(id)?,
        title: row.try_get("title")?,
        artist: row.try_get("artist")?,
        year: row.try_get("year")?,
        artwork_hash: row.try_get("artwork_hash")?,
        track_count: row.try_get("track_count")?,
        state: decision_state(row)?,
        pending_reason: row.try_get("pending_reason")?,
        score: row.try_get("score")?,
        paired_tracks: row.try_get("paired_tracks")?,
        named_by_files: row.try_get("named_by_files")?,
        release,
        filled: row.try_get("filled")?,
        credited: row.try_get("credited")?,
        accepting: row
            .try_get::<Option<String>, _>("accept_asked_by")?
            .is_some(),
        decided_at: row.try_get("decided_at")?,
        compared_at: row.try_get("compared_at")?,
    })
}
