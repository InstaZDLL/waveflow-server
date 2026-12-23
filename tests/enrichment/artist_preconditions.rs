//! What a decision about artists is taken on (RFC-032 decision 5): the very
//! artists that were counted for a batch, and the row that was looked at for
//! an artist asked about again.

use super::album_artists::{held, nirvana, NAMESAKE, NIRVANA};
use super::album_fixtures::{mbid, Shelf};

use uuid::Uuid;
use waveflow_server::services::{ArtistDecisionState, ReviewError};

/// Accepts together the artists the status counts, as a client does: with
/// the token that names them.
pub(super) async fn together(
    shelf: &Shelf,
    library: Uuid,
) -> (u64, waveflow_server::services::EnrichmentStatus) {
    let services = &shelf.state.services;
    let counted = services.enrichment_status(shelf.owner, library).await;
    let token = counted.unwrap().artists.credited_token.unwrap_or_default();
    match services
        .accept_credited_artists(shelf.owner, library, &token)
        .await
    {
        Ok(accepted) => accepted,
        // Nobody was counted, and nobody is there to take.
        Err(ReviewError::Moved) if token.is_empty() => (
            0,
            services
                .enrichment_status(shelf.owner, library)
                .await
                .unwrap(),
        ),
        Err(error) => panic!("{error:?}"),
    }
}

/// The token the status names its credited artists with.
async fn token(shelf: &Shelf, library: Uuid) -> Option<String> {
    let status = shelf
        .state
        .services
        .enrichment_status(shelf.owner, library)
        .await
        .unwrap();
    assert_eq!(
        status.artists.credited > 0,
        status.artists.credited_token.is_some()
    );
    status.artists.credited_token
}

async fn accept_named(shelf: &Shelf, library: Uuid, token: &str) -> Result<u64, ReviewError> {
    shelf
        .state
        .services
        .accept_credited_artists(shelf.owner, library, token)
        .await
        .map(|(accepted, _)| accepted)
}

/// The status names the artists it counts, and the batch takes those or
/// nobody: one proposed again after the count was read is not the one that
/// was confirmed, whatever the number says.
#[tokio::test]
async fn a_batch_counted_before_an_artist_was_proposed_again_accepts_nobody() {
    let (shelf, library) = held().await;
    shelf.pass().await;
    let counted = token(&shelf, library).await.unwrap();

    // What a pass proposing it afresh leaves: the same artist, the same
    // number, another moment.
    sqlx::query("UPDATE musicbrainz_artist_decision SET updated_at = updated_at + 1")
        .execute(shelf.state.db.pool())
        .await
        .unwrap();

    let stale = accept_named(&shelf, library, &counted).await;
    assert!(matches!(stale, Err(ReviewError::Moved)), "{stale:?}");
    assert_eq!(
        nirvana(&shelf, library).await.state,
        ArtistDecisionState::Pending
    );
    // The count read now names it.
    let now = token(&shelf, library).await.unwrap();
    assert_ne!(now, counted);
    assert_eq!(accept_named(&shelf, library, &now).await.unwrap(), 1);
    assert_eq!(token(&shelf, library).await, None);
}

/// A scan stamps no decision, and still changes who is vouched for: files
/// given another identifier take the artist out of the batch, and no date
/// says so. The token does: it names the artists, not a moment.
#[tokio::test]
async fn a_batch_counted_before_a_scan_changed_who_is_vouched_for_accepts_nobody() {
    let (shelf, library) = held().await;
    shelf.pass().await;
    let counted = token(&shelf, library).await.unwrap();
    let retag = |id: Option<String>| {
        sqlx::query("UPDATE artist SET musicbrainz_id = ? WHERE name = 'Nirvana'")
            .bind(id)
            .execute(shelf.state.db.pool())
    };

    retag(Some(mbid(NAMESAKE))).await.unwrap();
    assert_eq!(token(&shelf, library).await, None);
    let stale = accept_named(&shelf, library, &counted).await;
    assert!(matches!(stale, Err(ReviewError::Moved)), "{stale:?}");

    // As they were, they are the artists that were counted.
    retag(None).await.unwrap();
    assert_eq!(token(&shelf, library).await.as_deref(), Some(&*counted));
    assert_eq!(accept_named(&shelf, library, &counted).await.unwrap(), 1);
}

/// Looking again forgets the decision that was read. One somebody accepted
/// since is not that one: it stands, and whoever asked is told the artist
/// moved.
#[tokio::test]
async fn looking_again_from_a_row_read_earlier_takes_no_acceptance_back() {
    let (shelf, library) = held().await;
    shelf.pass().await;
    let services = shelf.state.services.clone();
    // Read a moment before it is accepted.
    sqlx::query("UPDATE musicbrainz_artist_decision SET updated_at = updated_at - 1000")
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    let read = nirvana(&shelf, library).await;
    services
        .accept_enrichment_artist(shelf.owner, library, read.artist_id, &mbid(NIRVANA))
        .await
        .unwrap();

    let retried = services
        .retry_enrichment_artist(shelf.owner, library, read.artist_id, read.updated_at)
        .await;

    assert!(matches!(retried, Err(ReviewError::Moved)), "{retried:?}");
    let now = nirvana(&shelf, library).await;
    assert_eq!(now.state, ArtistDecisionState::Accepted);
    // From the row as it is now, it is forgotten.
    services
        .retry_enrichment_artist(shelf.owner, library, read.artist_id, now.updated_at)
        .await
        .unwrap();
    assert_eq!(shelf.pass().await.artists_proposed, 1);
}
