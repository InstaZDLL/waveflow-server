//! What a library's owner and managers read and decide of its artists
//! (RFC-032 decisions 5 and 10): the candidates a pass found, accepting one,
//! refusing it, taking an acceptance back, and looking again.
//!
//! **Accepting one asks MusicBrainz again**, for the artist's own record, so
//! that what the artist's page shows is not what a search answered a month
//! ago. Accepting together those a matched album vouches for asks nothing:
//! only candidates whose record a pass already read are taken, with the facts
//! it read. Refusing and taking back ask nothing, and work with the
//! enrichment off.

use super::artists::{album_evidence, propose, still_there, ArtistDecisionState, Candidate};
use super::review::{detached, ReviewError};
use super::*;
use crate::remote::musicbrainz::MusicBrainzError;
use crate::storage::catalog::{record_library_event, LibraryChange};

/// An artist as MusicBrainz has it: what tells it from its namesakes, and
/// what an accepted one shows on its page.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct MusicBrainzArtist {
    /// The artist's MusicBrainz identifier.
    pub id: String,
    pub name: String,
    /// What MusicBrainz says to tell it from another of the same name.
    pub disambiguation: Option<String>,
    /// `Person`, `Group`, `Orchestra`… as MusicBrainz words it.
    pub kind: Option<String>,
    /// An ISO 3166-1 code.
    pub country: Option<String>,
    pub area: Option<String>,
    /// `YYYY`, `YYYY-MM` or `YYYY-MM-DD`: a birth, or a band's first year.
    pub begin_date: Option<String>,
    pub end_date: Option<String>,
    pub genres: Vec<String>,
}

/// One artist of a library, and what the engine found for it.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct EnrichmentArtist {
    pub artist_id: Uuid,
    pub name: String,
    pub state: ArtistDecisionState,
    /// The MusicBrainz artist it waits with, was accepted as or was refused;
    /// `null` when nothing was found.
    pub candidate: Option<MusicBrainzArtist>,
    /// How many of its albums are matched with a release crediting that
    /// artist alone, under this very name. Zero for a candidate a search by
    /// name found alone.
    pub album_evidence: i64,
    /// Whether its files carry that artist's identifier.
    pub named_by_files: bool,
    /// How sure the search was, between 0 and 1; 1 for a candidate read from
    /// an identifier.
    pub score: Option<f64>,
    pub compared_at: i64,
    pub updated_at: i64,
    pub decided_at: Option<i64>,
}

/// An artist of the review as someone read it: what looking again names, so
/// that the decision forgotten is the one that was looked at. A moment alone
/// would not tell two decisions written in the same millisecond apart, and
/// those are the ones that matter: a row read as waiting, and accepted by
/// someone else within the millisecond.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistRead {
    pub state: ArtistDecisionState,
    /// The `candidate.id` the row showed, `None` when it showed none.
    pub musicbrainz_id: Option<String>,
    pub updated_at: i64,
}

impl ArtistRead {
    pub fn of(artist: &EnrichmentArtist) -> Self {
        Self {
            state: artist.state,
            musicbrainz_id: artist
                .candidate
                .as_ref()
                .map(|candidate| candidate.id.clone()),
            updated_at: artist.updated_at,
        }
    }
}

/// How many of a library's artists are in each state. Only artists a track
/// still there names are counted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ToSchema)]
pub struct EnrichmentArtistCounts {
    pub total: i64,
    /// Not compared yet.
    pub undecided: i64,
    pub pending: i64,
    /// Of the `pending` ones, those a matched album vouches for and whose
    /// record was read: what accepting them together takes.
    pub credited: i64,
    /// What names those very artists, each with the candidate it waits with,
    /// `null` with none: accepting them together sends it back, and is
    /// refused if they are no longer the ones that were counted.
    pub credited_token: Option<String>,
    pub accepted: i64,
    pub rejected: i64,
    pub no_match: i64,
}

fn artist_from_row(row: &sqlx::sqlite::SqliteRow) -> Result<EnrichmentArtist, ServiceError> {
    let state: String = row.try_get("state")?;
    let genres: Option<String> = row.try_get("genres_json")?;
    let candidate = match (
        row.try_get::<Option<String>, _>("artist_mbid")?,
        row.try_get::<Option<String>, _>("candidate_name")?,
    ) {
        (Some(id), Some(name)) => Some(MusicBrainzArtist {
            id,
            name,
            disambiguation: row.try_get("disambiguation")?,
            kind: row.try_get("kind")?,
            country: row.try_get("country")?,
            area: row.try_get("area")?,
            begin_date: row.try_get("begin_date")?,
            end_date: row.try_get("end_date")?,
            genres: genres
                .as_deref()
                .and_then(|genres| serde_json::from_str(genres).ok())
                .unwrap_or_default(),
        }),
        _ => None,
    };
    Ok(EnrichmentArtist {
        artist_id: Uuid::parse_str(&row.try_get::<String, _>("artist_id")?)
            .map_err(|_| ServiceError::Unavailable)?,
        name: row.try_get("name")?,
        state: ArtistDecisionState::parse(&state).ok_or(ServiceError::Unavailable)?,
        candidate,
        album_evidence: row.try_get("evidence")?,
        named_by_files: row.try_get("named_by_files")?,
        score: row.try_get("score")?,
        compared_at: row.try_get("compared_at")?,
        updated_at: row.try_get("updated_at")?,
        decided_at: row.try_get("decided_at")?,
    })
}

/// One page of a library's artist decisions, or the one on `artist_id`, for a
/// caller already let in. A page leaves out the artists no track that is
/// there names; one asked for by name is answered all the same.
async fn artists_in(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    artist_id: Option<&str>,
    state: Option<ArtistDecisionState>,
    page: BrowsePage,
) -> Result<Vec<EnrichmentArtist>, ServiceError> {
    let rows = sqlx::query(concat!(
        "SELECT ad.artist_id, ar.name, ad.state, ad.artist_mbid, ad.name AS candidate_name, \
           ad.disambiguation, ad.kind, ad.country, ad.area, ad.begin_date, ad.end_date, \
           ad.genres_json, ad.score, ad.named_by_files, ad.compared_at, ad.updated_at, \
           ad.decided_at, ",
        album_evidence!(),
        " AS evidence \
         FROM musicbrainz_artist_decision ad JOIN artist ar ON ar.id = ad.artist_id \
         WHERE ad.library_id = ?1 AND (?2 IS NULL OR ad.state = ?2) \
           AND ((?3 IS NULL AND ",
        still_there!(),
        ") OR ad.artist_id = ?3) \
         ORDER BY ad.updated_at DESC, ad.artist_id LIMIT ?4 OFFSET ?5"
    ))
    .bind(library_id.to_string())
    .bind(state.map(ArtistDecisionState::as_str))
    .bind(artist_id)
    .bind(page.limit)
    .bind(page.offset)
    .fetch_all(&mut **tx)
    .await?;
    rows.iter().map(artist_from_row).collect()
}

async fn artist_in(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    artist_id: &str,
) -> Result<EnrichmentArtist, ReviewError> {
    let there: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM artist WHERE id = ? AND library_id = ?)")
            .bind(artist_id)
            .bind(library_id.to_string())
            .fetch_one(&mut **tx)
            .await?;
    if !there {
        return Err(ServiceError::NotFound.into());
    }
    artists_in(tx, library_id, Some(artist_id), None, BrowsePage::default())
        .await?
        .pop()
        .ok_or(ReviewError::NotWaiting)
}

/// How many of a library's artists are in each state.
pub(super) async fn artist_counts(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
) -> Result<EnrichmentArtistCounts, ServiceError> {
    let rows: Vec<(Option<String>, i64, i64)> = sqlx::query_as(concat!(
        "SELECT ad.state, COUNT(*), COALESCE(SUM(",
        credited!(),
        "), 0) \
         FROM artist ar LEFT JOIN musicbrainz_artist_decision ad ON ad.artist_id = ar.id \
         WHERE ar.library_id = ? AND ",
        still_there!(),
        " GROUP BY ad.state"
    ))
    .bind(library_id.to_string())
    .fetch_all(&mut **tx)
    .await?;
    let mut artists = EnrichmentArtistCounts::default();
    for (state, count, credited) in rows {
        artists.total += count;
        artists.credited += credited;
        *match state.as_deref().and_then(ArtistDecisionState::parse) {
            None => &mut artists.undecided,
            Some(ArtistDecisionState::Pending) => &mut artists.pending,
            Some(ArtistDecisionState::Accepted) => &mut artists.accepted,
            Some(ArtistDecisionState::Rejected) => &mut artists.rejected,
            Some(ArtistDecisionState::NoMatch) => &mut artists.no_match,
        } = count;
    }
    if artists.credited > 0 {
        artists.credited_token = Some(credited_token(tx, library_id).await?);
    }
    Ok(artists)
}

/// Whether an artist is one accepting together takes: it waits with a record
/// a pass read, for the files as they are, and a matched album vouches for
/// it. `ar` is the artist and `ad` its decision.
macro_rules! credited {
    () => {
        concat!(
            "ad.state = 'pending' AND ad.looked_up = 1 \
             AND ar.musicbrainz_id IS ad.files_id AND ",
            album_evidence!(),
            " > 0"
        )
    };
}
use credited;

/// What names the artists accepting together takes, as they are now: each
/// one, the candidate it waits with and when that was written. Dates alone
/// would not do: a scan makes an artist one of them, or no longer one, by
/// bringing files back or giving them another identifier, and stamps nothing.
async fn credited_token(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
) -> Result<String, sqlx::Error> {
    let artists: Vec<(String, String, i64)> = sqlx::query_as(concat!(
        "SELECT ad.artist_id, ad.artist_mbid, ad.updated_at \
           FROM musicbrainz_artist_decision ad JOIN artist ar ON ar.id = ad.artist_id \
          WHERE ad.library_id = ? AND ",
        credited!(),
        " AND ",
        still_there!(),
        " ORDER BY ad.artist_id"
    ))
    .bind(library_id.to_string())
    .fetch_all(&mut **tx)
    .await?;
    let mut hasher = blake3::Hasher::new();
    for (artist, candidate, written) in artists {
        hasher.update(format!("{artist} {candidate} {written}\n").as_bytes());
    }
    Ok(hasher.finalize().to_hex()[..32].to_owned())
}

/// Tells whoever mirrors the library that an artist reads differently: its
/// accepted facts are part of its page.
async fn announce(
    tx: &mut Transaction<'_, Sqlite>,
    library_id: Uuid,
    artist_id: Uuid,
    now: i64,
) -> Result<(), sqlx::Error> {
    record_library_event(
        tx,
        LibraryChange {
            library_id,
            entity_type: "artist",
            entity_id: artist_id,
            action: "upsert",
            payload: serde_json::json!({}),
            changed_at: now,
            // What the server derived is nobody's own echo.
            origin_device_id: None,
        },
    )
    .await
}

async fn decide(
    tx: &mut Transaction<'_, Sqlite>,
    artist_id: &str,
    state: ArtistDecisionState,
    user_id: Uuid,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "UPDATE musicbrainz_artist_decision SET state = ?, decided_by = ?, decided_at = ?, \
           updated_at = ? WHERE artist_id = ?",
    )
    .bind(state.as_str())
    .bind(user_id.to_string())
    .bind(now)
    .bind(now)
    .bind(artist_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// The identifier an artist's files carry now, as its row has it, and the
/// one they carried when it was last compared. A scan writes the first and
/// leaves the decision alone, so the two differ for a proposal made for the
/// files as they were.
async fn files_now_and_then(
    tx: &mut Transaction<'_, Sqlite>,
    artist_id: &str,
) -> Result<(Option<String>, Option<String>), sqlx::Error> {
    let files: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT ar.musicbrainz_id, ad.files_id FROM artist ar \
         LEFT JOIN musicbrainz_artist_decision ad ON ad.artist_id = ar.id \
         WHERE ar.id = ?",
    )
    .bind(artist_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(files.unwrap_or_default())
}

impl DomainServices {
    /// One page of a library's artists with the MusicBrainz artist each was
    /// compared with, the most recently decided first.
    pub async fn enrichment_artists(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        state: Option<ArtistDecisionState>,
        page: BrowsePage,
    ) -> Result<Vec<EnrichmentArtist>, ServiceError> {
        let mut tx = self.db.pool().begin().await?;
        curated_library(&mut tx, user_id, library_id).await?;
        artists_in(&mut tx, library_id, None, state, page).await
    }

    /// The facts an accepted artist shows, for whoever may read the artist.
    /// `None` for one nobody accepted.
    pub(crate) async fn accepted_musicbrainz_artist(
        &self,
        artist_id: Uuid,
    ) -> Result<Option<MusicBrainzArtist>, ServiceError> {
        let row = sqlx::query(
            "SELECT ad.artist_id, ar.name, ad.state, ad.artist_mbid, ad.name AS candidate_name, \
               ad.disambiguation, ad.kind, ad.country, ad.area, ad.begin_date, ad.end_date, \
               ad.genres_json, ad.score, ad.named_by_files, ad.compared_at, ad.updated_at, \
               ad.decided_at, 0 AS evidence \
             FROM musicbrainz_artist_decision ad JOIN artist ar ON ar.id = ad.artist_id \
             WHERE ad.artist_id = ? AND ad.state = 'accepted'",
        )
        .bind(artist_id.to_string())
        .fetch_optional(self.db.pool())
        .await?;
        Ok(match row {
            Some(row) => artist_from_row(&row)?.candidate,
            None => None,
        })
    }

    /// Accepts the MusicBrainz artist an artist waits with, read again from
    /// its own record. `musicbrainz_id` is the one that was looked at, and no
    /// other is accepted. One refused before can be accepted after all.
    pub async fn accept_enrichment_artist(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        artist_id: Uuid,
        musicbrainz_id: &str,
    ) -> Result<EnrichmentArtist, ReviewError> {
        let id = artist_id.to_string();
        let left = self.enrichment_engine.leavings();
        let (before, files, compared_with) = {
            let mut tx = self.db.pool().begin().await?;
            curated_library(&mut tx, user_id, library_id).await?;
            self.may_ask(&mut tx, library_id).await?;
            let before = artist_in(&mut tx, library_id, &id).await?;
            let (files, compared_with) = files_now_and_then(&mut tx, &id).await?;
            (before, files, compared_with)
        };
        let own = before
            .candidate
            .as_ref()
            .filter(|_| {
                matches!(
                    before.state,
                    ArtistDecisionState::Pending | ArtistDecisionState::Rejected
                )
            })
            .map(|candidate| candidate.id.clone())
            .ok_or(ReviewError::NotWaiting)?;
        // A pass has proposed another since they looked.
        if own != musicbrainz_id {
            return Err(ReviewError::Moved);
        }
        // A scan has given the artist another identifier since: the candidate
        // was proposed for files that said something else, and is asked about
        // again before it is accepted.
        if files != compared_with {
            return Err(ReviewError::Moved);
        }
        let wanted = own.clone();
        let asked = self
            .ask_catalogue(
                user_id,
                worker_jobs::CatalogueQuestion::Accept,
                move |musicbrainz| async move { musicbrainz.artist(&wanted).await },
            )
            .await
            .unwrap_or(Err(MusicBrainzError::Unreached));
        let record = match asked {
            Ok(record) => record.ok_or(ReviewError::Unfit)?,
            Err(MusicBrainzError::Refused) => return Err(ReviewError::Unfit),
            Err(error) => {
                tracing::warn!(artist_id = id, %error, "an accepted artist was not looked up");
                return Err(ServiceError::Unavailable.into());
            }
        };
        let score = before.score.unwrap_or(1.0);
        let candidate = Candidate::of_record(&record, score).ok_or(ReviewError::Unfit)?;

        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        // A role withdrawn while MusicBrainz was answering decides nothing.
        curated_library(&mut tx, user_id, library_id).await?;
        self.may_ask(&mut tx, library_id).await?;
        let unmoved = !self
            .enrichment_engine
            .left_since(&library_id.to_string(), left)
            && artist_in(&mut tx, library_id, &id).await.is_ok_and(|now| {
                // Not the albums that vouch for it, which a pass may have
                // added to meanwhile.
                now.state == before.state
                    && now.updated_at == before.updated_at
                    && now.candidate.map(|candidate| candidate.id) == Some(own.clone())
            });
        // A scan gave the artist another identifier while MusicBrainz was
        // answering: what was looked at is no longer what the files say, as
        // a pass would find, and the decision is not touched by a scan.
        if !unmoved || files_now_and_then(&mut tx, &id).await?.0 != files {
            return Err(ReviewError::Moved);
        }
        let now = now_ms();
        propose(
            &mut tx,
            &id,
            &library_id.to_string(),
            files.as_deref(),
            Some(&(candidate, before.named_by_files)),
            now,
        )
        .await?;
        decide(&mut tx, &id, ArtistDecisionState::Accepted, user_id, now).await?;
        announce(&mut tx, library_id, artist_id, now).await?;
        let artist = artist_in(&mut tx, library_id, &id).await?;
        tx.commit().await?;
        Ok(artist)
    }

    /// Accepts every artist of the library that waits with a candidate a
    /// matched album vouches for, and whose record a pass read. Nothing is
    /// asked of MusicBrainz: what is accepted is what was read then. `token`
    /// is the status's `artists.credited_token`, which names the artists that
    /// were counted: if they are no longer those, nothing is accepted, since
    /// the number that was confirmed was another set's. Says how
    /// many were accepted, and the library's status once they are: read in
    /// the transaction that accepts them, so that whoever asked is never told
    /// of a failure for a batch that went through.
    pub async fn accept_credited_artists(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        token: &str,
    ) -> Result<(u64, EnrichmentStatus), ReviewError> {
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        curated_library(&mut tx, user_id, library_id).await?;
        self.may_ask(&mut tx, library_id).await?;
        // Under the gate the scan and the pass write under too: the artists
        // named here are the ones the update below takes.
        if credited_token(&mut tx, library_id).await? != token {
            return Err(ReviewError::Moved);
        }
        let now = now_ms();
        let accepted: Vec<String> = sqlx::query_scalar(concat!(
            "UPDATE musicbrainz_artist_decision AS ad SET state = 'accepted', decided_by = ?1, \
               decided_at = ?2, updated_at = ?2 \
             FROM artist ar \
             WHERE ar.id = ad.artist_id AND ad.library_id = ?3 AND ",
            credited!(),
            " AND ",
            still_there!(),
            " RETURNING artist_id"
        ))
        .bind(user_id.to_string())
        .bind(now)
        .bind(library_id.to_string())
        .fetch_all(&mut *tx)
        .await?;
        for id in &accepted {
            let artist = Uuid::parse_str(id).map_err(|_| ServiceError::Unavailable)?;
            announce(&mut tx, library_id, artist, now).await?;
        }
        let status = self
            .enrichment_status_in(&mut tx, library_id, self.enrichment_engine.now())
            .await?;
        tx.commit().await?;
        Ok((accepted.len() as u64, status))
    }

    /// Refuses the candidate an artist waits with. No pass looks at the
    /// artist again unless it is retried.
    pub async fn reject_enrichment_artist(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        artist_id: Uuid,
        musicbrainz_id: &str,
    ) -> Result<EnrichmentArtist, ReviewError> {
        self.refuse_artist(
            user_id,
            library_id,
            artist_id,
            musicbrainz_id,
            ArtistDecisionState::Pending,
        )
        .await
    }

    /// Takes an acceptance back: the artist's page no longer shows the facts,
    /// and the artist is refused, so no pass proposes it again.
    pub async fn undo_enrichment_artist(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        artist_id: Uuid,
        musicbrainz_id: &str,
    ) -> Result<EnrichmentArtist, ReviewError> {
        self.refuse_artist(
            user_id,
            library_id,
            artist_id,
            musicbrainz_id,
            ArtistDecisionState::Accepted,
        )
        .await
    }

    async fn refuse_artist(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        artist_id: Uuid,
        musicbrainz_id: &str,
        from: ArtistDecisionState,
    ) -> Result<EnrichmentArtist, ReviewError> {
        let id = artist_id.to_string();
        let writer = self.db.writer_guard().await;
        let mut tx = self.db.begin_write(&writer).await?;
        curated_library(&mut tx, user_id, library_id).await?;
        let before = artist_in(&mut tx, library_id, &id).await?;
        if before.state != from {
            return Err(ReviewError::NotWaiting);
        }
        // A pass, or someone else, has decided of another since.
        if before
            .candidate
            .as_ref()
            .map(|candidate| candidate.id.as_str())
            != Some(musicbrainz_id)
        {
            return Err(ReviewError::Moved);
        }
        let now = now_ms();
        decide(&mut tx, &id, ArtistDecisionState::Rejected, user_id, now).await?;
        if from == ArtistDecisionState::Accepted {
            announce(&mut tx, library_id, artist_id, now).await?;
        }
        let artist = artist_in(&mut tx, library_id, &id).await?;
        tx.commit().await?;
        Ok(artist)
    }

    /// Forgets what was decided of an artist, and asks for a pass to look at
    /// it as if for the first time. `read` is the artist as it was read: one
    /// somebody has decided of since is not the one that was looked at, and
    /// an acceptance made meanwhile is not taken back by a row that did not
    /// show it.
    pub async fn retry_enrichment_artist(
        &self,
        user_id: Uuid,
        library_id: Uuid,
        artist_id: Uuid,
        read: ArtistRead,
    ) -> Result<(), ReviewError> {
        // Carried through without its caller, as an album's is: a request
        // given up while the row is being forgotten would otherwise leave an
        // artist nothing looks at until some other pass is asked for.
        let services = self.clone();
        detached(async move {
            let id = artist_id.to_string();
            {
                let writer = services.db.writer_guard().await;
                let mut tx = services.db.begin_write(&writer).await?;
                curated_library(&mut tx, user_id, library_id).await?;
                services.may_ask(&mut tx, library_id).await?;
                let before = artist_in(&mut tx, library_id, &id).await?;
                if ArtistRead::of(&before) != read {
                    return Err(ReviewError::Moved);
                }
                sqlx::query("DELETE FROM musicbrainz_artist_decision WHERE artist_id = ?")
                    .bind(&id)
                    .execute(&mut *tx)
                    .await?;
                if before.state == ArtistDecisionState::Accepted {
                    announce(&mut tx, library_id, artist_id, now_ms()).await?;
                }
                tx.commit().await?;
            }
            services.enrichment_engine.ask();
            Ok(())
        })
        .await
    }
}
