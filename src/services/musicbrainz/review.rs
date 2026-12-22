//! What a library's owner and managers decide of the albums the engine
//! compared (RFC-032 decisions 5, 6 and 10): accept, refuse, take back, and
//! look again.
//!
//! **Accepting asks MusicBrainz again**, so that nothing stale is written. It
//! shares the pass's pacer, which a pass waits on one request at a time: a
//! person gets the next slot. Refusing and taking back ask nothing, and work
//! with the enrichment off.

use waveflow_core::enrichment::resolve;

use super::pass::{checked, read_enrolled, recorded_decisions, Recorded};
use super::record::{self, Decided, Finding};
use super::*;
use crate::remote::musicbrainz::MusicBrainzError;

/// Why a decision on an album was not taken.
#[derive(Debug, thiserror::Error)]
pub enum ReviewError {
    /// The operator's switch or the library's is off, and this would ask.
    #[error("the enrichment is off")]
    Off,
    /// The album has no decision this applies to.
    #[error("the album is not waiting for that")]
    NotWaiting,
    /// The album, its decision or its library changed meanwhile.
    #[error("the album changed meanwhile")]
    Moved,
    /// The release is gone from MusicBrainz, or no track of the album is on it
    /// any more.
    #[error("the release no longer fits the album")]
    Unfit,
    #[error(transparent)]
    Service(#[from] ServiceError),
}

impl From<sqlx::Error> for ReviewError {
    fn from(error: sqlx::Error) -> Self {
        Self::Service(error.into())
    }
}

/// Carries `work` through whether its caller stays or not: one gone while the
/// change is being committed would leave it written and the pass not told.
pub(super) async fn detached<T: Send + 'static>(
    work: impl std::future::Future<Output = Result<T, ReviewError>> + Send + 'static,
) -> Result<T, ReviewError> {
    tokio::spawn(work)
        .await
        .map_err(|_| ServiceError::Unavailable)?
}

impl DomainServices {
    /// Applies the release an album waits with, looked up again: whatever its
    /// score, since someone looked at it. `release_id` is the one they looked
    /// at, and no other is applied. One refused before can be accepted after
    /// all.
    ///
    /// Not carried through without its caller, unlike the acts that wake the
    /// pass: one told that it took too long is not to find it done later.
    pub async fn accept_enrichment_album(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        album_id: Uuid,
        release_id: &str,
    ) -> Result<EnrichmentAlbum, ReviewError> {
        let id = album_id.to_string();
        // Before the library is read, as a pass does.
        let left = self.enrichment_engine.leavings();
        let (album, recorded) = {
            let mut tx = self.db.pool().begin().await?;
            curated_library(&mut tx, user_id, library_id).await?;
            self.may_ask(&mut tx, library_id).await?;
            read_enrolled(&mut tx, &id)
                .await?
                .filter(|(album, _)| album.library_id == library_id.to_string())
                .ok_or(ServiceError::NotFound)?
        };
        let own = recorded
            .as_ref()
            .filter(|recorded| waits(recorded.state))
            .and_then(|recorded| recorded.release_id.clone())
            .ok_or(ReviewError::NotWaiting)?;
        // A pass has proposed another since they looked.
        if own != release_id {
            return Err(ReviewError::Moved);
        }
        // One at a time for an account, like its searches of the catalogue, and
        // apart from them; bounded as a job's approval is: past it the caller is told so, and
        // nothing is applied after they were.
        let wanted = own.clone();
        let asked = self
            .ask_catalogue(
                user_id,
                worker_jobs::CatalogueQuestion::Accept,
                move |musicbrainz| async move { musicbrainz.release(&wanted).await },
            )
            .await
            .unwrap_or(Err(MusicBrainzError::Unreached));
        let release = match asked {
            Ok(release) => release.ok_or(ReviewError::Unfit)?,
            Err(MusicBrainzError::Refused) => return Err(ReviewError::Unfit),
            Err(error) => {
                tracing::warn!(album_id = id, %error, "an accepted album was not looked up");
                return Err(ServiceError::Unavailable.into());
            }
        };
        let from_tags = recorded
            .as_ref()
            .is_some_and(|recorded| recorded.is_named_by(&album));
        let resolution = resolve::resolution(&album.local, &release, from_tags);
        if resolution.score.paired == 0 {
            return Err(ReviewError::Unfit);
        }
        let applied = AlbumDecisionState::Applied;
        let finding = checked(Finding {
            state: applied,
            found: Some((resolution, release)),
            own: true,
        })
        .map_err(|_| ServiceError::Unavailable)?;

        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        // A role withdrawn while MusicBrainz was answering decides nothing.
        curated_library(&mut tx, user_id, library_id).await?;
        self.may_ask(&mut tx, library_id).await?;
        let unmoved = !self.enrichment_engine.left_since(&album.library_id, left)
            && read_enrolled(&mut tx, &id)
                .await?
                .is_some_and(|(now, then)| now.signature == album.signature && then == recorded);
        if !unmoved {
            return Err(ReviewError::Moved);
        }
        let decided = Decided {
            by: Some(user_id.to_string()),
            at: Some(now_ms()),
        };
        record::record(&mut tx, &album, &finding, applied, None, &decided).await?;
        if let Some((resolution, _)) = &finding.found {
            let fields = self.enrichment_engine.0.fields;
            record::fill(&mut tx, &album, resolution, fields).await?;
        }
        let album = enrichment_album_in(&mut tx, library_id, &id).await?;
        tx.commit().await?;
        // Its cover is the pass's to fetch, and nothing else would wake one.
        if self.enrichment_engine.0.fields.covers {
            self.enrichment_engine.ask();
        }
        Ok(album)
    }

    /// Whether anything may be asked about the library now.
    pub(super) async fn may_ask(
        &self,
        tx: &mut Transaction<'_, Sqlite>,
        library_id: Uuid,
    ) -> Result<(), ReviewError> {
        let enrolled: bool = sqlx::query_scalar("SELECT enrich FROM library WHERE id = ?")
            .bind(library_id.to_string())
            .fetch_one(&mut **tx)
            .await?;
        if enrolled && self.enrichment_engine.0.available {
            Ok(())
        } else {
            Err(ReviewError::Off)
        }
    }

    /// Accepts every confident album of the library, of those that were so at
    /// `as_of`, the status's `confident_as_of`: one decided since was not shown,
    /// and one whose files are all away now is not either. Each is looked up again by
    /// the background pass, ahead of the albums not compared yet, and applied
    /// if MusicBrainz still leaves no doubt. Answers at once, with how many now
    /// wait in the status. What was accepted stands, like any decision taken,
    /// if whoever took it is no longer a manager by the time it is applied.
    pub async fn accept_confident_albums(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        as_of: i64,
    ) -> Result<EnrichmentStatus, ReviewError> {
        let services = self.clone();
        detached(async move {
            let mut status = {
                let writer = services.db.writer_guard().await;
                let mut tx = services.db.begin_write(&writer).await?;
                curated_library(&mut tx, user_id, library_id).await?;
                services.may_ask(&mut tx, library_id).await?;
                sqlx::query(
                    "UPDATE musicbrainz_album_decision SET accept_asked_by = ?, \
                       accept_asked_at = ? \
                     WHERE library_id = ? AND state = 'confident' AND accept_asked_by IS NULL \
                       AND updated_at <= ? AND EXISTS (SELECT 1 FROM track t \
                         WHERE t.album_id = musicbrainz_album_decision.album_id \
                           AND t.is_available = 1)",
                )
                .bind(user_id.to_string())
                .bind(now_ms())
                .bind(library_id.to_string())
                .bind(as_of)
                .execute(&mut *tx)
                .await?;
                let now = services.enrichment_engine.now();
                let status = services
                    .enrichment_status_in(&mut tx, library_id, now)
                    .await?;
                tx.commit().await?;
                status
            };
            services.ask_for_pass(&mut status);
            Ok(status)
        })
        .await
    }

    /// Refuses the release an album waits with, and takes back whatever an
    /// earlier one filled. No pass looks at the album again unless it is retried.
    /// `release_id` is the one that was shown, and no other is refused.
    pub async fn reject_enrichment_album(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        album_id: Uuid,
        release_id: &str,
    ) -> Result<EnrichmentAlbum, ReviewError> {
        self.refuse(user_id, library_id, album_id, release_id, |state, _| {
            waits(state)
        })
        .await
    }

    /// Takes back what was filled of an album, and only that: a value its files
    /// or a correction have given since stays. The album is then refused, so no
    /// pass fills it again. `release_id` is the one its decision was shown with.
    pub async fn undo_enrichment_album(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        album_id: Uuid,
        release_id: &str,
    ) -> Result<EnrichmentAlbum, ReviewError> {
        self.refuse(
            user_id,
            library_id,
            album_id,
            release_id,
            |state, filled| filled || state == AlbumDecisionState::Applied,
        )
        .await
    }

    async fn refuse(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        album_id: Uuid,
        release_id: &str,
        applies: fn(AlbumDecisionState, bool) -> bool,
    ) -> Result<EnrichmentAlbum, ReviewError> {
        let id = album_id.to_string();
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        curated_library(&mut tx, user_id, library_id).await?;
        let recorded = album_decision(&mut tx, library_id, &id).await?;
        let filled = record::is_filled(&mut tx, &id).await?;
        if !applies(recorded.state, filled) {
            return Err(ReviewError::NotWaiting);
        }
        // A pass, or someone else, has decided of another since.
        if recorded.release_id.as_deref() != Some(release_id) {
            return Err(ReviewError::Moved);
        }
        record::take_back(&mut tx, &library_id.to_string(), &id).await?;
        let now = now_ms();
        sqlx::query(
            "UPDATE musicbrainz_album_decision SET state = 'rejected', pending_reason = NULL, \
               accept_asked_by = NULL, accept_asked_at = NULL, decided_by = ?, decided_at = ?, \
               updated_at = ? WHERE album_id = ?",
        )
        .bind(user_id.to_string())
        .bind(now)
        .bind(now)
        .bind(&id)
        .execute(&mut *tx)
        .await?;
        let album = enrichment_album_in(&mut tx, library_id, &id).await?;
        tx.commit().await?;
        Ok(album)
    }

    /// Forgets what was decided of an album, taking back what it filled, and
    /// asks for a pass to look at it as if for the first time.
    pub async fn retry_enrichment_album(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        album_id: Uuid,
    ) -> Result<(), ReviewError> {
        let services = self.clone();
        detached(async move {
            let id = album_id.to_string();
            {
                let writer = services.db.writer_guard().await;
                let mut tx = services.db.begin_write(&writer).await?;
                curated_library(&mut tx, user_id, library_id).await?;
                services.may_ask(&mut tx, library_id).await?;
                album_decision(&mut tx, library_id, &id).await?;
                record::take_back(&mut tx, &library_id.to_string(), &id).await?;
                sqlx::query("DELETE FROM musicbrainz_album_decision WHERE album_id = ?")
                    .bind(&id)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
            }
            services.enrichment_engine.ask();
            Ok(())
        })
        .await
    }
}

/// Whether an album in this state has a release someone may accept or refuse.
fn waits(state: AlbumDecisionState) -> bool {
    matches!(
        state,
        AlbumDecisionState::Confident | AlbumDecisionState::Pending | AlbumDecisionState::Rejected
    )
}

/// What was decided of an album of the library. One that is not the library's is not
/// found, as a foreign library is; one not compared yet waits for nothing.
async fn album_decision(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    album_id: &str,
) -> Result<Recorded, ReviewError> {
    let there: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM album WHERE id = ? AND library_id = ?)")
            .bind(album_id)
            .bind(library_id.to_string())
            .fetch_one(&mut **tx)
            .await?;
    if !there {
        return Err(ServiceError::NotFound.into());
    }
    recorded_decisions(tx, &[album_id.to_owned()])
        .await?
        .remove(album_id)
        .ok_or(ReviewError::NotWaiting)
}

/// One album of the library with its decision, in the transaction that wrote
/// it.
async fn enrichment_album_in(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    album_id: &str,
) -> Result<EnrichmentAlbum, ServiceError> {
    reads::enrichment_albums_in(tx, library_id, Some(album_id), None, BrowsePage::default())
        .await?
        .pop()
        .ok_or(ServiceError::NotFound)
}
