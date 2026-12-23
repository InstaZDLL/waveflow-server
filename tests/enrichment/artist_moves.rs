//! What moves under an artist's proposal (RFC-032 decision 5): a consent
//! withdrawn between two of its requests, and files that say something else
//! by the time it is accepted.

use super::album_artists::{a_month_on, held, nirvana, unvouched, NAMESAKE, NIRVANA};
use super::album_fixtures::{mbid, Shelf};

use waveflow_server::services::{ArtistDecisionState, ReviewError};

/// What a scan does to the artist's row when its files change identifier,
/// and no more: the decision is not a scan's to touch.
async fn retag(shelf: &Shelf, id: Option<String>) {
    let moved = sqlx::query("UPDATE artist SET musicbrainz_id = ? WHERE name = 'Nirvana'")
        .bind(id)
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    assert_eq!(moved.rows_affected(), 1);
}

/// An identifier MusicBrainz does not know is followed by a search by name,
/// and the consent is asked for again in between: a library taken out while
/// the identifier was read has no name sent after it.
#[tokio::test]
async fn a_library_taken_out_while_an_identifier_is_read_has_no_name_sent() {
    let (shelf, library) = unvouched().await;
    shelf.pass().await;
    a_month_on(&shelf).await;
    // One MusicBrainz has no record for.
    retag(&shelf, Some(mbid(4_242))).await;
    shelf.catalogue.artists_asked();
    shelf.catalogue.close();

    let services = shelf.state.services.clone();
    let pass = tokio::spawn(async move { services.enrich_due_albums().await });
    shelf.catalogue.wait_until_an_artist_is_asked().await;
    shelf
        .state
        .services
        .set_library_enrichment(shelf.owner, library, false)
        .await
        .unwrap();
    shelf.catalogue.open();
    let pass = pass.await.unwrap().unwrap();

    let asked = shelf.catalogue.artists_asked();
    assert_eq!(
        asked.len(),
        1,
        "a name was sent after the consent went: {asked:?}"
    );
    assert!(asked[0].ends_with(&mbid(4_242)), "{asked:?}");
    assert_eq!((pass.artists_proposed, pass.artists_unmatched), (0, 0));
}

/// A scan gives the artist another identifier after it was proposed, and
/// nothing compares a waiting proposal again: the batch leaves it, since what
/// it would accept was proposed for files that said something else.
#[tokio::test]
async fn a_proposal_the_files_have_moved_from_is_left_out_of_the_batch() {
    let (shelf, library) = held().await;
    shelf.pass().await;
    assert_eq!(nirvana(&shelf, library).await.album_evidence, 1);
    retag(&shelf, Some(mbid(NAMESAKE))).await;

    let (together, status) = shelf
        .state
        .services
        .accept_credited_artists(shelf.owner, library)
        .await
        .unwrap();

    // The count says what the batch takes, and it takes nothing.
    assert_eq!((together, status.artists.credited), (0, 0));
    assert_eq!(
        nirvana(&shelf, library).await.state,
        ArtistDecisionState::Pending
    );
    // Back as they were, it is the proposal it was.
    retag(&shelf, None).await;
    let together = shelf
        .state
        .services
        .accept_credited_artists(shelf.owner, library)
        .await
        .unwrap()
        .0;
    assert_eq!(together, 1);
}

/// The same for whoever accepts one: files that changed before the click,
/// and not only while MusicBrainz answers, and nothing is asked of it.
#[tokio::test]
async fn a_proposal_the_files_have_moved_from_is_not_accepted() {
    let (shelf, library) = held().await;
    shelf.pass().await;
    let found = nirvana(&shelf, library).await;
    retag(&shelf, Some(mbid(NAMESAKE))).await;
    shelf.catalogue.artists_asked();

    let accepted = shelf
        .state
        .services
        .accept_enrichment_artist(shelf.owner, library, found.artist_id, &mbid(NIRVANA))
        .await;

    assert!(matches!(accepted, Err(ReviewError::Moved)), "{accepted:?}");
    assert!(shelf.catalogue.artists_asked().is_empty());
    assert_eq!(
        nirvana(&shelf, library).await.state,
        ArtistDecisionState::Pending
    );
}
