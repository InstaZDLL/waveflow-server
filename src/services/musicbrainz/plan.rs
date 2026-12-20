//! What a pass has before it (RFC-032 decision 4): the albums due in every
//! enrolled library, in the order they are asked about.

use std::collections::VecDeque;

use super::album::load_albums;
use super::credits::credits_owed;
use super::pass::{due, recorded_decisions, NO_MATCH_RETRY_MS, PAGE};
use super::*;

/// One library's albums waiting their turn.
pub(super) struct Queue {
    /// The library, after when it was created: its place in the order.
    pub library: (i64, String),
    pub albums: VecDeque<String>,
}

impl DomainServices {
    /// The albums due in every enrolled library: those a manager accepted, who
    /// is waiting, then those never compared, then those whose signature moved
    /// or that are now applied on their own, then the old `no_match` ones.
    ///
    /// Apart, and for after all of them, come those whose last turn failed,
    /// the longest ago first. Five that always fail end a pass: anywhere else
    /// they would keep every pass from the same albums, of their library or of
    /// another.
    pub(super) async fn due_albums(
        &self,
    ) -> Result<(VecDeque<Queue>, VecDeque<Queue>), sqlx::Error> {
        let libraries: Vec<(i64, String)> = sqlx::query_as(
            "SELECT created_at, id FROM library WHERE enrich = 1 ORDER BY created_at, id",
        )
        .fetch_all(self.db.pool())
        .await?;
        let now = now_ms();
        let auto_apply = self.enrichment_engine.0.auto_apply;
        let credits = self.enrichment_engine.0.fields.credits;
        let covers = self.enrichment_engine.0.fields.covers;
        let failed = self.enrichment_engine.failed().clone();
        let mut queues = VecDeque::with_capacity(libraries.len());
        let mut failing: Vec<(Failure, Queue)> = Vec::new();
        for library in libraries {
            let rows: Vec<(String, Option<String>, Option<i64>, bool)> = sqlx::query_as(
                "SELECT al.id, d.state, d.compared_at, d.accept_asked_by IS NOT NULL \
                 FROM album al \
                 LEFT JOIN musicbrainz_album_decision d ON d.album_id = al.id \
                 WHERE al.library_id = ? AND EXISTS (SELECT 1 FROM track t \
                   WHERE t.album_id = al.id AND t.is_available = 1) \
                 ORDER BY al.created_at, al.id",
            )
            .bind(&library.1)
            .fetch_all(self.db.pool())
            .await?;
            let uncovered = if covers {
                let mut connection = self.db.pool().acquire().await?;
                cover::owed_in(&mut connection, &library.1).await?
            } else {
                HashSet::new()
            };
            let (mut accepted, mut never) = (Vec::new(), Vec::new());
            let (mut moved, mut old) = (Vec::new(), Vec::new());
            // Last: an album whose credits or cover are owed reads as it
            // should in every other respect, and one that does not comes first.
            let mut owed = Vec::new();
            let mut compared = Vec::new();
            for (id, state, compared_at, asked) in rows {
                match (state.as_deref(), compared_at) {
                    _ if asked => accepted.push(id),
                    (None, _) => never.push(id),
                    (Some("no_match"), Some(at)) if at <= now - NO_MATCH_RETRY_MS => old.push(id),
                    _ => compared.push(id),
                }
            }
            for page in compared.chunks(PAGE) {
                let mut connection = self.db.pool().acquire().await?;
                let recorded = recorded_decisions(&mut connection, page).await?;
                for album in load_albums(&mut connection, page).await? {
                    let tagged = album.tagged_release.as_deref();
                    let recorded = recorded.get(&album.id);
                    let year = album.file_year;
                    if due(&album.signature, tagged, year, recorded, auto_apply, now).is_some() {
                        moved.push(album.id);
                    } else if credits_owed(recorded, credits).is_some()
                        || uncovered.contains(&album.id)
                    {
                        owed.push(album.id);
                    }
                }
            }
            let mut albums = VecDeque::new();
            for id in accepted
                .into_iter()
                .chain(never)
                .chain(moved)
                .chain(old)
                .chain(owed)
            {
                match failed.get(&id) {
                    None => albums.push_back(id),
                    Some(failure) => failing.push((
                        *failure,
                        Queue {
                            library: library.clone(),
                            albums: VecDeque::from([id]),
                        },
                    )),
                }
            }
            if !albums.is_empty() {
                queues.push_back(Queue { library, albums });
            }
        }
        failing.sort_by_key(|(failure, _)| failure.order);
        self.enrichment_engine.keep_failures(
            &failing
                .iter()
                .flat_map(|(_, queue)| queue.albums.iter().map(String::as_str))
                .collect(),
        );
        Ok((
            queues,
            failing.into_iter().map(|(_, queue)| queue).collect(),
        ))
    }
}
