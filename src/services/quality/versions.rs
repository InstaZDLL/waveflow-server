//! A track's versions, with what tells them apart (RFC-036 decision 6).

use super::*;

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
        let managed = format!("{}/", crate::services::uploads::MANAGED_DIR);
        let rows = sqlx::query(concat!(
            "SELECT * FROM (SELECT s.*, ",
            quality_verdict_sql!(),
            " AS q_verdict, ta.cutoff_hz AS q_cutoff_hz, ta.wall_db AS q_wall_db, \
               ta.effective_bits AS q_effective_bits, ta.analyzed_at AS q_analyzed_at \
             FROM (",
            song_select!(),
            // The group is named by the track that stands for it. Three
            // lookups by key rather than one join with alternatives, which
            // reads the library: the track asked for, the one that stands
            // for it, and those that point at that one, through the index
            // on what they point at.
            " AND t.id IN ( \
                 SELECT ? \
                 UNION SELECT COALESCE(me.version_of, me.id) FROM track me WHERE me.id = ? \
                 UNION SELECT o.id FROM track me JOIN track o \
                   ON o.version_of = COALESCE(me.version_of, me.id) \
                  AND o.version_of IS NOT NULL \
                 WHERE me.id = ?)) AS s JOIN track t ON t.id = s.id",
            quality_join!(),
            ") AS q ORDER BY q.version_of IS NOT NULL, q.duration_ms, q.id"
        ))
        .bind(user_id.to_string())
        .bind(track_id.to_string())
        .bind(track_id.to_string())
        .bind(track_id.to_string())
        .fetch_all(self.db.pool())
        .await?;
        if rows.is_empty() {
            return Err(ServiceError::NotFound);
        }
        let mut qualities = Vec::with_capacity(rows.len());
        let mut songs = Vec::with_capacity(rows.len());
        for row in rows {
            qualities.push(super::reads::quality_from_row(&row, "q_")?);
            songs.push(song_from_row(row)?);
        }
        // A track that went missing keeps its group until the versions are
        // drawn again, and its other versions would answer for it: the one
        // asked for has to be among them.
        if !songs.iter().any(|song| song.id == track_id) {
            return Err(ServiceError::NotFound);
        }
        attach_song_relations(&mut *self.db.pool().acquire().await?, user_id, &mut songs).await?;
        Ok(songs
            .into_iter()
            .zip(qualities)
            .map(|(song, quality)| TrackVersion {
                received: song.relative_path.starts_with(&managed),
                relative_path: song.relative_path.clone(),
                song,
                quality,
            })
            .collect())
    }
}
