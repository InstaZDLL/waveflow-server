//! The edition an approval freezes, read from MusicBrainz rather than taken
//! from the approver (RFC-033 decision 4 and the order of the work's step 3).
//!
//! The approval names a release; the server fetches it through RFC-032's
//! client, checks that it belongs to the release group the request named, and
//! freezes its tracklist from what MusicBrainz answered. No client vouches for
//! an edition or a tracklist any more, so no file can later reach a library on
//! a group and an edition that only a client said belonged together.

use super::requests::optional_id;
use super::*;
use crate::remote::musicbrainz::MusicBrainzError;
use waveflow_core::metadata::musicbrainz::Release;

/// The longest an approval waits on MusicBrainz, its turn behind the pacer
/// and the service's retries included: the longest request an operator may
/// allow, and half a minute more. Past it the approval answers
/// `musicbrainz_unavailable`, and its route's timeout leaves room for that.
pub const APPROVAL_LOOKUP_BUDGET: std::time::Duration = std::time::Duration::from_secs(
    crate::config::MusicBrainzSettings::MAX_REQUEST_TIMEOUT.as_secs() + 30,
);

impl DomainServices {
    /// The edition `release_mbid` names, read from MusicBrainz, once it is
    /// known to belong to `group`.
    ///
    /// Called before the writer gate: it waits on the network, and on the
    /// process-wide pacer behind it.
    pub(super) async fn edition_from_musicbrainz(
        &self,
        release_mbid: Uuid,
        group: Uuid,
    ) -> Result<ReleaseEdition, JobError> {
        let musicbrainz = self.musicbrainz();
        let mbid = release_mbid.to_string();
        // In a task of its own, which runs to its end whatever becomes of
        // the caller: the pacer hands a turn out when it is asked and never
        // takes one back, so a lookup given up on while it waited would leave
        // its turn unused and every later caller one turn further away.
        let asked = tokio::spawn(async move { musicbrainz.release(&mbid).await });
        let Ok(Ok(answer)) = tokio::time::timeout(APPROVAL_LOOKUP_BUDGET, asked).await else {
            return Err(JobError::CatalogueUnavailable);
        };
        let release = match answer {
            Ok(Some(release)) => release,
            // A release MusicBrainz does not know is no edition of anything.
            Ok(None) | Err(MusicBrainzError::Refused) => {
                return Err(ServiceError::Invalid.into());
            }
            Err(MusicBrainzError::Off | MusicBrainzError::Unreached) => {
                return Err(JobError::CatalogueUnavailable);
            }
        };
        edition_of(&release, release_mbid, group)
    }
}

/// A pending release job of `library_id` that `actor_id` may decide: its
/// kind, the edition its request named if any, and its release group. Read on
/// the caller's connection, so under the gate it is the state the write acts
/// on.
pub(super) async fn pending_release(
    connection: &mut SqliteConnection,
    actor_id: Uuid,
    library_id: Uuid,
    job_id: Uuid,
) -> Result<(String, Option<Uuid>, Option<Uuid>), ServiceError> {
    require_steward(connection, actor_id, library_id).await?;
    let row = sqlx::query(
        "SELECT kind, state, release_group_mbid, release_mbid FROM worker_job \
         WHERE id = ? AND library_id = ?",
    )
    .bind(job_id.to_string())
    .bind(library_id.to_string())
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(ServiceError::NotFound)?;
    if row.try_get::<String, _>("state")? != "pending" {
        return Err(ServiceError::Conflict);
    }
    let kind: String = row.try_get("kind")?;
    if kind != KIND_ACQUIRE_RELEASE {
        return Err(ServiceError::Invalid);
    }
    Ok((
        kind,
        optional_id(row.try_get("release_mbid")?)?,
        optional_id(row.try_get("release_group_mbid")?)?,
    ))
}

/// The edition an approval fetches: the one it names, or the one the request
/// named. A job a member asked for by edition takes that edition only.
pub(super) fn chosen_release(
    asked: Option<Uuid>,
    named: Option<Uuid>,
) -> Result<Uuid, ServiceError> {
    match (asked, named) {
        (Some(asked), Some(named)) if asked != named => Err(ServiceError::Invalid),
        (_, Some(release)) | (Some(release), None) => Ok(release),
        (None, None) => Err(ServiceError::Invalid),
    }
}

/// The edition `release` describes, checked against the release asked for and
/// the group the request named, and held to the bounds every frozen edition
/// keeps.
pub(super) fn edition_of(
    release: &Release,
    release_mbid: Uuid,
    group: Uuid,
) -> Result<ReleaseEdition, JobError> {
    // The answer is about the release asked for, or it answers nothing.
    if parse_mbid(&release.id)? != release_mbid {
        return Err(JobError::CatalogueUnavailable);
    }
    let in_group = release
        .release_group
        .as_ref()
        .map(|found| parse_mbid(&found.id))
        .transpose()?;
    if in_group != Some(group) {
        return Err(JobError::EditionNotInGroup);
    }
    let artist: String = release
        .artist_credit
        .iter()
        .map(|credit| {
            format!(
                "{}{}",
                credit.name,
                credit.joinphrase.as_deref().unwrap_or("")
            )
        })
        .collect();
    Ok(validated_edition(&ReleaseEdition {
        release_mbid,
        title: clipped(&release.title, TEXT_MAX_CHARS),
        artist: clipped(&artist, TEXT_MAX_CHARS),
        tracks: tracklist(release)?,
    })?)
}

/// The tracks `release` lists, medium by medium, as an edition freezes them.
/// A track without a recording, or a list past the bound, is no tracklist an
/// edition can be frozen from.
fn tracklist(release: &Release) -> Result<Vec<ReleaseTrack>, JobError> {
    let mut tracks = Vec::new();
    for (medium_index, medium) in release.media.iter().enumerate() {
        let disc = medium.position.unwrap_or(medium_index as i64 + 1);
        for (track_index, track) in medium.tracks.iter().enumerate() {
            // A tracklist past the bound is refused below, before it is
            // copied whole: the count is MusicBrainz's, not a caller's, but a
            // payload is still bounded.
            if tracks.len() > TRACKS_MAX {
                return Err(ServiceError::Invalid.into());
            }
            let recording = track.recording.as_ref().ok_or(ServiceError::Invalid)?;
            tracks.push(ReleaseTrack {
                track_mbid: parse_mbid(&track.id)?,
                recording_mbid: parse_mbid(&recording.id)?,
                disc,
                position: track.position.unwrap_or(track_index as i64 + 1),
                title: clipped(&track.title, TRACK_TITLE_MAX_CHARS),
                length_ms: track.length.or(recording.length),
            });
        }
    }
    Ok(tracks)
}

/// An identifier MusicBrainz answered. One that does not parse is an answer
/// the server cannot act on, as if the service had not been reached.
pub(super) fn parse_mbid(value: &str) -> Result<Uuid, JobError> {
    value.parse().map_err(|_| JobError::CatalogueUnavailable)
}

/// A text MusicBrainz answered, made one line and cut to `max` characters, so
/// a long title shortens the display rather than refusing the approval.
pub(super) fn clipped(value: &str, max: usize) -> String {
    let line: String = value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    line.trim()
        .chars()
        .take(max)
        .collect::<String>()
        .trim()
        .to_owned()
}
