//! Which albums vouch for an artist's candidate (RFC-032 decision 5): only
//! those the library still has.

use super::album_artists::{artists, nirvana, record, NIRVANA, RELEASE};
use super::album_fixtures::{artist, instance_set, nevermind, release, Record};

use waveflow_server::services::ArtistDecisionState;

/// The artist is kept by an album MusicBrainz has nothing for, and the album
/// that was matched has lost its files: nothing the library holds says who
/// this artist is, and a namesake's facts would be published on its word.
#[tokio::test]
async fn an_album_with_no_track_left_vouches_for_nobody() {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.auto_apply = true;
        config.musicbrainz.fields.covers = false;
    })
    .await;
    let held = nevermind();
    let unmatched = Record {
        title: "Demo Tape",
        artist: "Nirvana",
        tagged: None,
        titles: &["One", "Two"],
    };
    let library = shelf.library("gone", &[nevermind(), unmatched]).await;
    shelf
        .catalogue
        .knows(release(RELEASE, held.title, held.artist, held.titles));
    shelf
        .catalogue
        .knows_artist(artist(NIRVANA, "Nirvana", "90s US grunge band"));
    shelf.enrol(library).await;
    shelf.pass().await;
    let found = nirvana(&shelf, library).await;
    assert_eq!(
        (found.state, found.album_evidence),
        (ArtistDecisionState::Pending, 1)
    );

    // The matched album's files go; the other album keeps the artist listed.
    let gone = sqlx::query("UPDATE track SET is_available = 0 WHERE album_title = 'Nevermind'")
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    assert!(gone.rows_affected() > 0);

    let now = nirvana(&shelf, library).await;
    assert_eq!(
        (now.state, now.album_evidence),
        (ArtistDecisionState::Pending, 0)
    );
    let together = shelf
        .state
        .services
        .accept_credited_artists(shelf.owner, library)
        .await
        .unwrap()
        .0;
    assert_eq!(together, 0);
    assert_eq!(
        nirvana(&shelf, library).await.state,
        ArtistDecisionState::Pending
    );

    // Compared anew, it is not read from the record that album's release
    // credited either.
    sqlx::query("DELETE FROM musicbrainz_artist_decision")
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    shelf.catalogue.artists_asked();
    shelf.pass().await;
    let asked = shelf.catalogue.artists_asked();
    assert!(
        !asked.iter().any(|asked| asked.ends_with(&record(NIRVANA))),
        "the record a missing album's release credited was read: {asked:?}"
    );
    assert_eq!(
        artists(&shelf, library)
            .await
            .into_iter()
            .map(|artist| artist.album_evidence)
            .sum::<i64>(),
        0
    );
}
