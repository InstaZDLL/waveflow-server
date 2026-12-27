//! A track's versions, with what tells them apart (RFC-036 decision 6), the
//! page that lists a library's groups, and the pin (decision 8).

use std::collections::HashMap;

use super::*;

/// The versions a filter names, with their measured quality. `$filter` is
/// appended to [`song_select!`], whose first bind is the account.
macro_rules! versions_select {
    ($filter:literal) => {
        concat!(
            "SELECT * FROM (SELECT s.*, ",
            quality_verdict_sql!(),
            " AS q_verdict, ta.cutoff_hz AS q_cutoff_hz, ta.wall_db AS q_wall_db, \
               ta.effective_bits AS q_effective_bits, ta.analyzed_at AS q_analyzed_at, \
               t.version_pinned_at IS NOT NULL AS q_pinned \
             FROM (",
            song_select!(),
            $filter,
            ") AS s JOIN track t ON t.id = s.id",
            quality_join!(),
            ") AS q ORDER BY q.version_of IS NOT NULL, q.duration_ms, q.id"
        )
    };
}

impl DomainServices {
    /// The group a track is in: itself and every other version of it that is
    /// still there, the one that stands for them first, then by duration.
    /// One entry for a track alone.
    ///
    /// For anyone who may read the track. `NotFound` for a track the account
    /// cannot see, as for one that does not exist.
    pub async fn track_versions(
        &self,
        user_id: Uuid,
        track_id: Uuid,
    ) -> Result<Vec<TrackVersion>, ServiceError> {
        let rows = {
            let mut connection = self.db.pool().acquire().await?;
            version_rows(&mut connection, user_id, track_id).await?
        };
        self.versions_from(user_id, rows).await
    }

    /// The groups of a library, a page of them: every track that has another
    /// version, with its versions, in the order of the sleeve (RFC-036
    /// decision 8). For the library's owners and managers; anyone else gets
    /// the `404` of a library they are not in.
    pub async fn library_duplicates(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        page: BrowsePage,
    ) -> Result<DuplicateGroups, ServiceError> {
        // One read transaction for the check and the three reads: a pin set
        // between two of them would name a group by one track in the page
        // and by another in its versions, and the group would be in neither.
        let mut tx = self.db.pool().begin().await?;
        curated_library(&mut tx, user_id, library_id).await?;
        let library = library_id.to_string();
        // A group is named by the track that stands for it, and that track
        // is found from those that point at it: a group is a track another
        // one is a version of, whatever a count not yet drawn again says.
        // Read through the index of the tracks that carry either field,
        // whose condition is repeated word for word so that the planner
        // takes it, rather than through every track of the library.
        macro_rules! standing {
            () => {
                "t.is_available = 1 AND t.id IN ( \
                   SELECT o.version_of FROM track o INDEXED BY track_versioned_idx \
                   WHERE o.library_id = ? \
                     AND (o.version_of IS NOT NULL OR o.version_count <> 1) \
                     AND o.version_of IS NOT NULL AND o.is_available = 1)"
            };
        }
        let total: i64 =
            sqlx::query_scalar(concat!("SELECT COUNT(*) FROM track t WHERE ", standing!()))
                .bind(&library)
                .fetch_one(&mut *tx)
                .await?;
        let standing: Vec<String> = sqlx::query_scalar(concat!(
            "SELECT t.id FROM track t LEFT JOIN track_override ovr ON ovr.track_id = t.id \
             WHERE ",
            standing!(),
            " ORDER BY t.album_title COLLATE NOCASE NULLS LAST, \
                      COALESCE(ovr.disc_number, t.disc_number) NULLS LAST, \
                      COALESCE(ovr.track_number, t.track_number) NULLS LAST, \
                      COALESCE(ovr.title, t.title) COLLATE NOCASE, t.id LIMIT ? OFFSET ?"
        ))
        .bind(&library)
        .bind(page.limit)
        .bind(page.offset)
        .fetch_all(&mut *tx)
        .await?;
        let named = serde_json::to_string(&standing).map_err(|_| ServiceError::Invalid)?;
        let rows = sqlx::query(versions_select!(
            // By key, then through the index on what a version points at.
            " AND t.library_id = ? \
              AND t.id IN (SELECT value FROM json_each(?) \
                UNION SELECT o.id FROM track o \
                  WHERE o.version_of IS NOT NULL \
                    AND o.version_of IN (SELECT value FROM json_each(?)))"
        ))
        .bind(user_id.to_string())
        .bind(&library)
        .bind(&named)
        .bind(&named)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let mut by_group: HashMap<Uuid, Vec<TrackVersion>> = HashMap::new();
        for version in self.versions_from(user_id, rows).await? {
            by_group
                .entry(version.song.version_of.unwrap_or(version.song.id))
                .or_default()
                .push(version);
        }
        let groups = standing
            .iter()
            .filter_map(|id| by_group.remove(&Uuid::parse_str(id).ok()?))
            .map(|versions| DuplicateGroup {
                exact: versions.iter().enumerate().any(|(index, one)| {
                    versions[..index]
                        .iter()
                        .any(|other| other.song.full_hash == one.song.full_hash)
                }),
                versions,
            })
            .collect();
        Ok(DuplicateGroups { total, groups })
    }

    /// Pins a version, or takes its pin off (RFC-036 decision 8).
    ///
    /// A pinned track stands for whatever group it is in, before every other
    /// rule of decision 5; without a pin the choice goes back to them. A pin
    /// is for the library, and its owners and managers set it: anyone else
    /// gets the `404` of a track they cannot see. Answers the track's group
    /// as it is drawn with the change.
    pub async fn set_version_pin(
        &self,
        user_id: Uuid,
        track_id: Uuid,
        pinned: bool,
    ) -> Result<Vec<TrackVersion>, ServiceError> {
        let track = track_id.to_string();
        let rows = {
            let _writer = self.db.writer_guard().await;
            let mut tx = self.db.begin_write(&_writer).await?;
            // A track that is not there is in no group: its pin would do
            // nothing, and it answers as it does everywhere else.
            let library: Option<String> = sqlx::query_scalar(
                "SELECT t.library_id FROM track t \
                 JOIN library_member m ON m.library_id = t.library_id \
                 WHERE t.id = ? AND m.user_id = ? AND t.is_available = 1",
            )
            .bind(&track)
            .bind(user_id.to_string())
            .fetch_optional(&mut *tx)
            .await?;
            let library_id = parse_uuid(library.ok_or(ServiceError::NotFound)?)?;
            curated_library(&mut tx, user_id, library_id).await?;
            let now = now_ms();
            if pinned {
                // Kept as it is on a track already pinned: a request sent
                // again because its answer was lost is not a new decision,
                // and must not pass over a pin somebody made in between.
                // And later than every pin of the library, whatever the
                // clock says: two made in one millisecond, or one made after
                // the clock went back, are still ordered as they were made.
                sqlx::query(
                    "UPDATE track SET version_pinned_at = MAX(?, COALESCE( \
                       (SELECT MAX(o.version_pinned_at) FROM track o \
                        WHERE o.library_id = ? AND o.version_pinned_at IS NOT NULL), 0) + 1) \
                     WHERE id = ? AND version_pinned_at IS NULL",
                )
                .bind(now)
                .bind(library_id.to_string())
                .bind(&track)
                .execute(&mut *tx)
                .await?;
            } else {
                sqlx::query("UPDATE track SET version_pinned_at = NULL WHERE id = ?")
                    .bind(&track)
                    .execute(&mut *tx)
                    .await?;
            }
            crate::services::track_versions::draw_versions_of(
                &mut tx,
                library_id,
                std::slice::from_ref(&track),
                now,
            )
            .await?;
            // The group this write made, read before it is let go of: read
            // after, it could be somebody else's later choice, or nothing
            // at all for a track a scan has just marked missing.
            let rows = version_rows(&mut tx, user_id, track_id).await?;
            tx.commit().await?;
            rows
        };
        self.versions_from(user_id, rows).await
    }

    async fn versions_from(
        &self,
        user_id: Uuid,
        rows: Vec<sqlx::sqlite::SqliteRow>,
    ) -> Result<Vec<TrackVersion>, ServiceError> {
        let managed = format!("{}/", crate::services::uploads::MANAGED_DIR);
        let mut facts = Vec::with_capacity(rows.len());
        let mut songs = Vec::with_capacity(rows.len());
        for row in rows {
            facts.push((
                super::reads::quality_from_row(&row, "q_")?,
                row.try_get::<bool, _>("q_pinned")?,
            ));
            songs.push(song_from_row(row)?);
        }
        attach_song_relations(&mut *self.db.pool().acquire().await?, user_id, &mut songs).await?;
        Ok(songs
            .into_iter()
            .zip(facts)
            .map(|(song, (quality, pinned))| TrackVersion {
                received: song.relative_path.starts_with(&managed),
                relative_path: song.relative_path.clone(),
                song,
                quality,
                pinned,
            })
            .collect())
    }
}

/// The rows of the group a track is in, as [`versions_select!`] reads them,
/// on the connection given: a write that answers with the group it made
/// reads it before it commits. `NotFound` for a track the account cannot
/// see, as for one that does not exist.
async fn version_rows(
    connection: &mut sqlx::SqliteConnection,
    user_id: Uuid,
    track_id: Uuid,
) -> Result<Vec<sqlx::sqlite::SqliteRow>, ServiceError> {
    let rows = sqlx::query(versions_select!(
        // The group is named by the track that stands for it. Three lookups
        // by key rather than one join with alternatives, which reads the
        // library: the track asked for, the one that stands for it, and
        // those that point at that one, through the index on what they
        // point at.
        " AND t.id IN ( \
             SELECT ? \
             UNION SELECT COALESCE(me.version_of, me.id) FROM track me WHERE me.id = ? \
             UNION SELECT o.id FROM track me JOIN track o \
               ON o.version_of = COALESCE(me.version_of, me.id) \
              AND o.version_of IS NOT NULL \
             WHERE me.id = ?)"
    ))
    .bind(user_id.to_string())
    .bind(track_id.to_string())
    .bind(track_id.to_string())
    .bind(track_id.to_string())
    .fetch_all(&mut *connection)
    .await?;
    // A track that went missing keeps its group until the versions are
    // drawn again, and its other versions would answer for it: the one
    // asked for has to be among them.
    let asked = track_id.to_string();
    let mut among = false;
    for row in &rows {
        among |= row.try_get::<String, _>("id")? == asked;
    }
    if !among {
        return Err(ServiceError::NotFound);
    }
    Ok(rows)
}
