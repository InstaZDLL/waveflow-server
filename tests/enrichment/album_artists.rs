//! The artists of an enrolled library, compared with MusicBrainz (RFC-032
//! decision 5): what a pass proposes for each and from what, and what an owner
//! or a manager then decides of it. An artist is never applied on its own.

use super::album_fixtures::{artist, instance_set, mbid, nevermind, release, Record, Shelf};

use uuid::Uuid;
use waveflow_server::services::{
    ArtistDecisionState, BrowsePage, EnrichmentArtist, MusicBrainzArtist, ReviewError,
};

/// The release the album is matched with, and the artist it credits.
pub(super) const RELEASE: u32 = 1;
pub(super) const NIRVANA: u32 = RELEASE + 900;
/// Another artist of the same name, which no release here credits.
pub(super) const NAMESAKE: u32 = 7_000;

/// A library holding the album, matched on its own, with MusicBrainz knowing
/// the artist its release credits.
pub(super) async fn held() -> (Shelf, Uuid) {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.auto_apply = true;
        // The covers are another file's, and would only add requests here.
        config.musicbrainz.fields.covers = false;
    })
    .await;
    let record = nevermind();
    let library = shelf.library("artists", &[nevermind()]).await;
    shelf
        .catalogue
        .knows(release(RELEASE, record.title, record.artist, record.titles));
    shelf
        .catalogue
        .knows_artist(artist(NIRVANA, "Nirvana", "90s US grunge band"));
    shelf.enrol(library).await;
    (shelf, library)
}

/// A library holding an album MusicBrainz has no release for, so that nothing
/// vouches for its artist.
pub(super) async fn unvouched() -> (Shelf, Uuid) {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.auto_apply = true;
        config.musicbrainz.fields.covers = false;
    })
    .await;
    let library = shelf
        .library(
            "unvouched",
            &[Record {
                title: "Demo Tape",
                artist: "Nirvana",
                tagged: None,
                titles: &["One", "Two"],
            }],
        )
        .await;
    shelf.enrol(library).await;
    (shelf, library)
}

pub(super) async fn artists(shelf: &Shelf, library: Uuid) -> Vec<EnrichmentArtist> {
    shelf
        .state
        .services
        .enrichment_artists(shelf.owner, library, None, BrowsePage::default())
        .await
        .unwrap()
}

pub(super) async fn nirvana(shelf: &Shelf, library: Uuid) -> EnrichmentArtist {
    artists(shelf, library)
        .await
        .into_iter()
        .find(|artist| artist.name == "Nirvana")
        .expect("no decision on the artist")
}

/// What the artist's page shows of MusicBrainz.
async fn shown(shelf: &Shelf, artist: Uuid) -> Option<MusicBrainzArtist> {
    shelf
        .state
        .services
        .artist_page(shelf.owner, artist)
        .await
        .unwrap()
        .enrichment
        .unwrap()
        .musicbrainz
}

async fn artist_events(shelf: &Shelf) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM library_event WHERE entity_type = 'artist' AND action = 'upsert'",
    )
    .fetch_one(shelf.state.db.pool())
    .await
    .unwrap()
}

pub(super) fn record(n: u32) -> String {
    format!("/artist/{}", mbid(n))
}

#[tokio::test]
async fn an_artist_a_matched_album_credits_is_proposed_from_its_record() {
    let (shelf, library) = held().await;

    let pass = shelf.pass().await;

    assert_eq!((pass.applied, pass.artists_proposed), (1, 1));
    let found = nirvana(&shelf, library).await;
    assert_eq!(found.state, ArtistDecisionState::Pending);
    assert_eq!((found.album_evidence, found.named_by_files), (1, false));
    assert_eq!(
        found.candidate,
        Some(MusicBrainzArtist {
            id: mbid(NIRVANA),
            name: "Nirvana".into(),
            disambiguation: Some("90s US grunge band".into()),
            kind: Some("Group".into()),
            country: Some("US".into()),
            area: Some("Aberdeen".into()),
            begin_date: Some("1987".into()),
            end_date: Some("1994-04-05".into()),
            genres: vec!["Grunge".into(), "Alternative Rock".into()],
        })
    );
    // Read by its identifier, with no search: the album said which one.
    assert_eq!(shelf.catalogue.artists_asked(), [record(NIRVANA)]);

    // Whatever the operator's setting applies of albums, an artist waits.
    assert_eq!(shown(&shelf, found.artist_id).await, None);
    let status = shelf
        .state
        .services
        .enrichment_status(shelf.owner, library)
        .await
        .unwrap();
    assert_eq!(
        (
            status.artists.total,
            status.artists.pending,
            status.artists.credited,
            status.artists.accepted,
        ),
        (1, 1, 1, 0)
    );

    // Compared: a later pass asks nothing of it.
    let again = shelf.pass().await;
    assert_eq!(again.artists_proposed, 0);
    assert!(shelf.catalogue.artists_asked().is_empty());
}

#[tokio::test]
async fn the_artists_an_album_vouches_for_are_accepted_together_without_asking() {
    let (shelf, library) = held().await;
    shelf.pass().await;
    shelf.catalogue.artists_asked();
    let before = artist_events(&shelf).await;
    let found = nirvana(&shelf, library).await;

    let accepted = shelf
        .state
        .services
        .accept_credited_artists(shelf.owner, library)
        .await
        .unwrap()
        .0;

    assert_eq!(accepted, 1);
    assert!(shelf.catalogue.artists_asked().is_empty());
    let now = nirvana(&shelf, library).await;
    assert_eq!(now.state, ArtistDecisionState::Accepted);
    assert_eq!(shown(&shelf, found.artist_id).await, found.candidate);
    assert_eq!(artist_events(&shelf).await, before + 1);
    // Nothing left to take.
    let again = shelf
        .state
        .services
        .accept_credited_artists(shelf.owner, library)
        .await
        .unwrap()
        .0;
    assert_eq!(again, 0);
}

#[tokio::test]
async fn an_artist_found_by_name_alone_waits_and_is_read_when_accepted() {
    let (shelf, library) = unvouched().await;
    shelf
        .catalogue
        .knows_artist(artist(NIRVANA, "Nirvana", "90s US grunge band"));

    let pass = shelf.pass().await;

    assert_eq!((pass.no_match, pass.artists_proposed), (1, 1));
    let found = nirvana(&shelf, library).await;
    assert_eq!(
        (found.state, found.album_evidence),
        (ArtistDecisionState::Pending, 0)
    );
    let candidate = found.candidate.clone().unwrap();
    assert_eq!(candidate.id, mbid(NIRVANA));
    // A search answers with less than a record does.
    assert_eq!((candidate.area, candidate.genres.len()), (None, 0));
    assert_eq!(shelf.catalogue.artists_asked(), ["artist:\"Nirvana\""]);

    // Nothing vouches for it, so accepting together leaves it.
    let together = shelf
        .state
        .services
        .accept_credited_artists(shelf.owner, library)
        .await
        .unwrap()
        .0;
    assert_eq!(together, 0);

    let accepted = shelf
        .state
        .services
        .accept_enrichment_artist(shelf.owner, library, found.artist_id, &mbid(NIRVANA))
        .await
        .unwrap();

    assert_eq!(accepted.state, ArtistDecisionState::Accepted);
    assert_eq!(shelf.catalogue.artists_asked(), [record(NIRVANA)]);
    let facts = shown(&shelf, found.artist_id).await.unwrap();
    assert_eq!(
        (facts.area.as_deref(), facts.genres.len()),
        (Some("Aberdeen"), 2)
    );
}

/// Two bands of one name: the search cannot tell which the library holds, so
/// the candidate is doubted, and it waits like any other.
#[tokio::test]
async fn a_name_two_artists_share_is_doubted() {
    let (shelf, library) = unvouched().await;
    shelf
        .catalogue
        .knows_artist(artist(NIRVANA, "Nirvana", "90s US grunge band"));
    shelf
        .catalogue
        .knows_artist(artist(NAMESAKE, "Nirvana", "60s UK band"));

    shelf.pass().await;

    let found = nirvana(&shelf, library).await;
    assert_eq!(found.state, ArtistDecisionState::Pending);
    let score = found.score.unwrap();
    assert!(score < 0.7, "a namesake did not lower the score: {score}");
}

#[tokio::test]
async fn an_artist_nothing_is_found_for_is_asked_about_again_a_month_later() {
    let (shelf, library) = unvouched().await;

    let pass = shelf.pass().await;

    assert_eq!((pass.artists_proposed, pass.artists_unmatched), (0, 1));
    let none = nirvana(&shelf, library).await;
    assert_eq!(
        (none.state, none.candidate),
        (ArtistDecisionState::NoMatch, None)
    );
    assert_eq!(shelf.catalogue.artists_asked().len(), 1);

    shelf.pass().await;
    assert!(shelf.catalogue.artists_asked().is_empty());

    // Thirty days on, MusicBrainz has it.
    sqlx::query("UPDATE musicbrainz_artist_decision SET compared_at = compared_at - ?")
        .bind(31_i64 * 24 * 60 * 60 * 1000)
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    shelf
        .catalogue
        .knows_artist(artist(NIRVANA, "Nirvana", "90s US grunge band"));
    assert_eq!(shelf.pass().await.artists_proposed, 1);
    assert_eq!(
        nirvana(&shelf, library).await.state,
        ArtistDecisionState::Pending
    );
}

#[tokio::test]
async fn the_identifier_the_files_carry_is_read_and_not_searched_for() {
    let (shelf, library) = unvouched().await;
    shelf
        .catalogue
        .knows_artist(artist(NAMESAKE, "Nirvana", "60s UK band"));
    sqlx::query("UPDATE artist SET musicbrainz_id = ? WHERE name = 'Nirvana'")
        .bind(mbid(NAMESAKE))
        .execute(shelf.state.db.pool())
        .await
        .unwrap();

    shelf.pass().await;

    let found = nirvana(&shelf, library).await;
    assert!(found.named_by_files);
    assert_eq!(found.candidate.unwrap().id, mbid(NAMESAKE));
    assert_eq!(shelf.catalogue.artists_asked(), [record(NAMESAKE)]);
}

#[tokio::test]
async fn a_refused_artist_is_not_proposed_again_until_it_is_retried() {
    let (shelf, library) = held().await;
    shelf.pass().await;
    let found = nirvana(&shelf, library).await;
    let services = &shelf.state.services;

    // Another artist than the one that was read is not decided on.
    let moved = services
        .reject_enrichment_artist(shelf.owner, library, found.artist_id, &mbid(NAMESAKE))
        .await;
    assert!(matches!(moved, Err(ReviewError::Moved)), "{moved:?}");

    let refused = services
        .reject_enrichment_artist(shelf.owner, library, found.artist_id, &mbid(NIRVANA))
        .await
        .unwrap();
    assert_eq!(refused.state, ArtistDecisionState::Rejected);
    shelf.catalogue.artists_asked();
    shelf.pass().await;
    assert!(shelf.catalogue.artists_asked().is_empty());
    // Nor taken with the others.
    let together = services
        .accept_credited_artists(shelf.owner, library)
        .await
        .unwrap()
        .0;
    assert_eq!(together, 0);

    services
        .retry_enrichment_artist(shelf.owner, library, found.artist_id)
        .await
        .unwrap();
    assert_eq!(shelf.pass().await.artists_proposed, 1);
    assert_eq!(
        nirvana(&shelf, library).await.state,
        ArtistDecisionState::Pending
    );
}

#[tokio::test]
async fn undoing_an_acceptance_takes_the_facts_off_the_artists_page() {
    let (shelf, library) = held().await;
    shelf.pass().await;
    let found = nirvana(&shelf, library).await;
    let services = &shelf.state.services;
    services
        .accept_credited_artists(shelf.owner, library)
        .await
        .unwrap();
    assert!(shown(&shelf, found.artist_id).await.is_some());
    let before = artist_events(&shelf).await;

    // An artist that waits has nothing to undo; an accepted one has nothing
    // to refuse.
    let refused = services
        .reject_enrichment_artist(shelf.owner, library, found.artist_id, &mbid(NIRVANA))
        .await;
    assert!(
        matches!(refused, Err(ReviewError::NotWaiting)),
        "{refused:?}"
    );

    let undone = services
        .undo_enrichment_artist(shelf.owner, library, found.artist_id, &mbid(NIRVANA))
        .await
        .unwrap();

    assert_eq!(undone.state, ArtistDecisionState::Rejected);
    assert_eq!(shown(&shelf, found.artist_id).await, None);
    assert_eq!(artist_events(&shelf).await, before + 1);
    // And one refused can be accepted after all.
    let after_all = services
        .accept_enrichment_artist(shelf.owner, library, found.artist_id, &mbid(NIRVANA))
        .await
        .unwrap();
    assert_eq!(after_all.state, ArtistDecisionState::Accepted);
}

/// With the library taken out nothing is asked: accepting is refused, since it
/// reads the record, and refusing still works, since it asks nothing.
#[tokio::test]
async fn a_library_taken_out_accepts_nothing_and_still_refuses() {
    let (shelf, library) = held().await;
    shelf.pass().await;
    let found = nirvana(&shelf, library).await;
    let services = &shelf.state.services;
    services
        .set_library_enrichment(shelf.owner, library, false)
        .await
        .unwrap();
    shelf.catalogue.artists_asked();

    let accepted = services
        .accept_enrichment_artist(shelf.owner, library, found.artist_id, &mbid(NIRVANA))
        .await;
    assert!(matches!(accepted, Err(ReviewError::Off)), "{accepted:?}");
    let together = services.accept_credited_artists(shelf.owner, library).await;
    assert!(matches!(together, Err(ReviewError::Off)), "{together:?}");
    assert!(shelf.catalogue.artists_asked().is_empty());

    let refused = services
        .reject_enrichment_artist(shelf.owner, library, found.artist_id, &mbid(NIRVANA))
        .await
        .unwrap();
    assert_eq!(refused.state, ArtistDecisionState::Rejected);
}

/// MusicBrainz has dropped the artist since it was proposed: there is nothing
/// to accept, and the artist is left as it was.
#[tokio::test]
async fn an_artist_gone_from_musicbrainz_is_not_accepted() {
    let (shelf, library) = unvouched().await;
    shelf
        .catalogue
        .knows_artist(artist(NIRVANA, "Nirvana", "90s US grunge band"));
    shelf.pass().await;
    let found = nirvana(&shelf, library).await;
    shelf.catalogue.fail(&record(NIRVANA), 404);

    let accepted = shelf
        .state
        .services
        .accept_enrichment_artist(shelf.owner, library, found.artist_id, &mbid(NIRVANA))
        .await;

    assert!(matches!(accepted, Err(ReviewError::Unfit)), "{accepted:?}");
    assert_eq!(
        nirvana(&shelf, library).await.state,
        ArtistDecisionState::Pending
    );
}

/// A library taken out while its artists are being gone through: the list was
/// read before, and the name of the next artist must not be sent all the same.
/// Taking a library out withdraws a consent, and wakes no pass.
#[tokio::test]
async fn a_library_taken_out_during_a_pass_has_no_more_names_sent() {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.fields.covers = false;
    })
    .await;
    let records = [
        Record {
            title: "First Tape",
            artist: "Alpha",
            tagged: None,
            titles: &["One"],
        },
        Record {
            title: "Second Tape",
            artist: "Beta",
            tagged: None,
            titles: &["Two"],
        },
    ];
    let library = shelf.library("leaving", &records).await;
    shelf.enrol(library).await;
    // The albums and the artists once, with nothing found; then only the
    // artists are due again, a month on.
    shelf.pass().await;
    sqlx::query("UPDATE musicbrainz_artist_decision SET compared_at = compared_at - ?")
        .bind(31_i64 * 24 * 60 * 60 * 1000)
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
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
    pass.await.unwrap().unwrap();

    let asked = shelf.catalogue.artists_asked();
    assert_eq!(
        asked.len(),
        1,
        "a name was sent after the consent went: {asked:?}"
    );
}

/// The same, over the routes: a page by state, a decision that names the
/// candidate it was read with, and the review closed to whoever is neither an
/// owner nor a manager of the library.
#[tokio::test]
async fn the_routes_page_the_artists_and_decide_of_one() {
    use axum::http::StatusCode;
    use waveflow_server::storage::database::LibraryRole;
    let (shelf, library) = held().await;
    shelf.pass().await;
    let root = format!("/api/v2/libraries/{library}/enrichment");
    let token = shelf.token.clone();

    let (status, pending) = shelf
        .call(
            "GET",
            &format!("{root}/artists?state=pending"),
            &token,
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(pending.as_array().unwrap().len(), 1);
    assert_eq!(pending[0]["name"], "Nirvana");
    assert_eq!(pending[0]["candidate"]["id"], mbid(NIRVANA));
    assert_eq!(pending[0]["album_evidence"], 1);
    let artist = pending[0]["artist_id"].as_str().unwrap().to_owned();
    let (status, _) = shelf
        .call("GET", &format!("{root}/artists?state=sure"), &token, None)
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // A member reads none of it, and decides of nothing.
    let member = shelf
        .somebody("artist-member", library, Some(LibraryRole::Listener))
        .await;
    let (status, _) = shelf
        .call("GET", &format!("{root}/artists"), &member, None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = shelf
        .call(
            "POST",
            &format!("{root}/artists/accept-credited"),
            &member,
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    for act in ["accept", "reject", "undo"] {
        let (status, _) = shelf
            .call(
                "POST",
                &format!("{root}/artists/{artist}/{act}"),
                &member,
                Some(serde_json::json!({ "musicbrainz_id": mbid(NIRVANA) })),
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{act}");
    }
    let (status, _) = shelf
        .call(
            "POST",
            &format!("{root}/artists/{artist}/retry"),
            &member,
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // Nor does an artist of this library answer under another library's path.
    let other = shelf.library("other", &[]).await;
    let (status, _) = shelf
        .call(
            "POST",
            &format!("/api/v2/libraries/{other}/enrichment/artists/{artist}/reject"),
            &token,
            Some(serde_json::json!({ "musicbrainz_id": mbid(NIRVANA) })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let decide = |act: &str, id: String| {
        let path = format!("{root}/artists/{artist}/{act}");
        let body = serde_json::json!({ "musicbrainz_id": id });
        let shelf = &shelf;
        let token = token.clone();
        async move { shelf.call("POST", &path, &token, Some(body)).await }
    };
    let (status, moved) = decide("accept", mbid(NAMESAKE)).await;
    assert_eq!(
        (status, moved["code"].as_str()),
        (StatusCode::CONFLICT, Some("enrichment_moved"))
    );
    let (status, accepted) = decide("accept", mbid(NIRVANA)).await;
    assert_eq!(
        (status, &accepted["state"]),
        (StatusCode::OK, &"accepted".into())
    );
    let (status, undone) = decide("undo", mbid(NIRVANA)).await;
    assert_eq!(
        (status, &undone["state"]),
        (StatusCode::OK, &"rejected".into())
    );
    let (status, again) = decide("undo", mbid(NIRVANA)).await;
    assert_eq!(
        (status, again["code"].as_str()),
        (StatusCode::CONFLICT, Some("enrichment_not_waiting"))
    );

    let (status, _) = shelf
        .call(
            "POST",
            &format!("{root}/artists/{artist}/retry"),
            &token,
            None,
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    shelf.pass().await;
    let (status, together) = shelf
        .call(
            "POST",
            &format!("{root}/artists/accept-credited"),
            &token,
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(together["artists"]["accepted"], 1);
    assert_eq!(together["artists"]["credited"], 0);
}

/// The same when the library is deleted outright, which is not taking it out:
/// nothing records that it left, and its artists are simply no longer there
/// to be asked about.
#[tokio::test]
async fn a_library_deleted_during_a_pass_has_no_more_names_sent() {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.fields.covers = false;
    })
    .await;
    let records = [
        Record {
            title: "First Tape",
            artist: "Alpha",
            tagged: None,
            titles: &["One"],
        },
        Record {
            title: "Second Tape",
            artist: "Beta",
            tagged: None,
            titles: &["Two"],
        },
    ];
    let library = shelf.library("deleted", &records).await;
    shelf.enrol(library).await;
    shelf.pass().await;
    sqlx::query("UPDATE musicbrainz_artist_decision SET compared_at = compared_at - ?")
        .bind(31_i64 * 24 * 60 * 60 * 1000)
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    shelf.catalogue.artists_asked();
    shelf.catalogue.close();

    let services = shelf.state.services.clone();
    let pass = tokio::spawn(async move { services.enrich_due_albums().await });
    shelf.catalogue.wait_until_an_artist_is_asked().await;
    shelf
        .state
        .services
        .delete_library(
            waveflow_server::services::LibraryActor::operator(shelf.owner),
            library,
            "deleted",
        )
        .await
        .unwrap();
    shelf.catalogue.open();
    pass.await.unwrap().unwrap();

    let asked = shelf.catalogue.artists_asked();
    assert_eq!(
        asked.len(),
        1,
        "a name of a deleted library was sent: {asked:?}"
    );
}

/// An album matched after its artist was found by name vouches for it, but
/// what the artist waits with is still only what a search answered: accepting
/// together takes records a pass has read, and leaves this one to be accepted
/// on its own, which reads it.
#[tokio::test]
async fn an_artist_vouched_for_later_is_not_accepted_with_what_a_search_answered() {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.auto_apply = true;
        config.musicbrainz.fields.covers = false;
    })
    .await;
    let record = nevermind();
    let library = shelf.library("later", &[nevermind()]).await;
    shelf
        .catalogue
        .knows_artist(artist(NIRVANA, "Nirvana", "90s US grunge band"));
    shelf.enrol(library).await;
    // MusicBrainz has no release yet: the artist is found by name.
    shelf.pass().await;
    assert_eq!(nirvana(&shelf, library).await.album_evidence, 0);

    // Then it has, and the album is looked at again.
    shelf
        .catalogue
        .knows(release(RELEASE, record.title, record.artist, record.titles));
    let album = shelf.decision(library, "Nevermind").await.album_id;
    shelf
        .state
        .services
        .retry_enrichment_album(shelf.owner, library, album)
        .await
        .unwrap();
    assert_eq!(shelf.pass().await.applied, 1);

    let vouched = nirvana(&shelf, library).await;
    assert_eq!(
        (vouched.state, vouched.album_evidence),
        (ArtistDecisionState::Pending, 1)
    );
    let status = shelf
        .state
        .services
        .enrichment_status(shelf.owner, library)
        .await
        .unwrap();
    assert_eq!((status.artists.pending, status.artists.credited), (1, 0));
    let together = shelf
        .state
        .services
        .accept_credited_artists(shelf.owner, library)
        .await
        .unwrap()
        .0;
    assert_eq!(together, 0);
}

/// A month on: the artists nothing was found for are due again.
pub(super) async fn a_month_on(shelf: &Shelf) {
    sqlx::query("UPDATE musicbrainz_artist_decision SET compared_at = compared_at - ?")
        .bind(31_i64 * 24 * 60 * 60 * 1000)
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
}

/// A credit split files an album under another artist without the album
/// being compared again. What its release said, it said of the artist the
/// album had then: it is no evidence for the one it has now, which is neither
/// read from it nor accepted on it.
#[tokio::test]
async fn an_album_filed_under_another_artist_since_vouches_for_nobody() {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.auto_apply = true;
        config.musicbrainz.fields.covers = false;
    })
    .await;
    let held = nevermind();
    let other = Record {
        title: "Demo Tape",
        artist: "Somebody",
        tagged: None,
        titles: &["One", "Two"],
    };
    let library = shelf.library("split", &[nevermind(), other]).await;
    shelf
        .catalogue
        .knows(release(RELEASE, held.title, held.artist, held.titles));
    shelf
        .catalogue
        .knows_artist(artist(NIRVANA, "Nirvana", "90s US grunge band"));
    shelf.enrol(library).await;
    shelf.pass().await;
    assert_eq!(nirvana(&shelf, library).await.album_evidence, 1);

    // What a split does to the album's row, and no more: the decision stays.
    let moved = sqlx::query(
        "UPDATE album SET album_artist_id = (SELECT id FROM artist WHERE name = 'Somebody') \
         WHERE title = 'Nevermind'",
    )
    .execute(shelf.state.db.pool())
    .await
    .unwrap();
    assert_eq!(moved.rows_affected(), 1);
    sqlx::query(
        "DELETE FROM musicbrainz_artist_decision \
         WHERE artist_id = (SELECT id FROM artist WHERE name = 'Somebody')",
    )
    .execute(shelf.state.db.pool())
    .await
    .unwrap();
    shelf.catalogue.artists_asked();
    shelf.pass().await;

    let asked = shelf.catalogue.artists_asked();
    assert!(
        !asked.iter().any(|asked| asked.ends_with(&record(NIRVANA))),
        "the record a release credited to another artist was read: {asked:?}"
    );
    let somebody = artists(&shelf, library)
        .await
        .into_iter()
        .find(|artist| artist.name == "Somebody")
        .unwrap();
    assert_eq!(
        (somebody.state, somebody.album_evidence),
        (ArtistDecisionState::NoMatch, 0)
    );
    assert_eq!(nirvana(&shelf, library).await.album_evidence, 0);
    let together = shelf
        .state
        .services
        .accept_credited_artists(shelf.owner, library)
        .await
        .unwrap()
        .0;
    assert_eq!(together, 0);
}

const SIX: [&str; 6] = ["Alpha", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot"];

/// Which of the six were asked about since the last look.
fn asked_of_six(shelf: &Shelf) -> Vec<&'static str> {
    let asked = shelf.catalogue.artists_asked();
    SIX.into_iter()
        .filter(|name| asked.iter().any(|asked| asked.contains(name)))
        .collect()
}

/// Five failures in a row end the artists of a pass. With six artists
/// MusicBrainz fails for, the five that come first must not have every pass
/// to themselves: the one that failed longest ago goes first among them.
#[tokio::test]
async fn the_artists_that_failed_take_turns() {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.fields.covers = false;
    })
    .await;
    let titles: Vec<String> = SIX.iter().map(|name| format!("{name} Tape")).collect();
    let records: Vec<Record<'_>> = SIX
        .iter()
        .zip(&titles)
        .map(|(artist, title)| Record {
            title,
            artist,
            tagged: None,
            titles: &["One"],
        })
        .collect();
    let library = shelf.library("turns", &records).await;
    shelf.enrol(library).await;
    // The albums and the artists once, with nothing found; then only the
    // artists are due, and MusicBrainz fails for each of them.
    shelf.pass().await;
    a_month_on(&shelf).await;
    asked_of_six(&shelf);
    for name in SIX {
        shelf.catalogue.fail(name, 503);
    }

    shelf.pass().await;
    let first = asked_of_six(&shelf);
    assert_eq!(first.len(), 5, "{first:?}");
    shelf.pass().await;
    let second = asked_of_six(&shelf);
    let sixth = *SIX.iter().find(|name| !first.contains(name)).unwrap();
    assert!(second.contains(&sixth), "{second:?}");
    let waited = *first.iter().find(|name| !second.contains(name)).unwrap();

    shelf.pass().await;
    let third = asked_of_six(&shelf);
    assert!(
        third.contains(&waited) && third.contains(&sixth),
        "the same five had the pass again: {third:?}, after {first:?} and {second:?}"
    );
}

/// What the artists tell of MusicBrainz goes where the albums' does: one
/// artist it fails for, in a pass where nothing answered, is an outage, and
/// its failing again is not news.
#[tokio::test]
async fn an_artist_musicbrainz_fails_for_is_told_as_an_album_is() {
    let (shelf, _) = unvouched().await;
    assert!(!shelf.pass().await.unreachable);
    a_month_on(&shelf).await;
    shelf.catalogue.fail("Nirvana", 503);

    let failed = shelf.pass().await;

    assert_eq!((failed.failed, failed.unreachable), (1, true));
    shelf.catalogue.mend();
    let mended = shelf.pass().await;
    assert_eq!((mended.artists_unmatched, mended.unreachable), (1, false));
}

/// A scan that gives an artist another identifier while MusicBrainz answers
/// has made the answer another artist's: it is not written, and the artist is
/// asked about again with what its files now say.
#[tokio::test]
async fn an_answer_for_an_identifier_the_files_no_longer_carry_is_dropped() {
    let (shelf, library) = unvouched().await;
    shelf.pass().await;
    a_month_on(&shelf).await;
    shelf
        .catalogue
        .knows_artist(artist(NAMESAKE, "Nirvana", "60s UK band"));
    shelf.catalogue.artists_asked();
    shelf.catalogue.close();

    let services = shelf.state.services.clone();
    let pass = tokio::spawn(async move { services.enrich_due_albums().await });
    shelf.catalogue.wait_until_an_artist_is_asked().await;
    sqlx::query("UPDATE artist SET musicbrainz_id = ? WHERE name = 'Nirvana'")
        .bind(mbid(NIRVANA))
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    shelf.catalogue.open();
    let pass = pass.await.unwrap().unwrap();

    assert_eq!((pass.artists_proposed, pass.dropped), (0, 1));
    assert_eq!(
        nirvana(&shelf, library).await.state,
        ArtistDecisionState::NoMatch
    );
}

/// The same for whoever accepts: the files giving the artist another
/// identifier while its record is read again move nothing of the decision,
/// and what was looked at is no longer what they say.
#[tokio::test]
async fn an_artist_whose_files_changed_identifier_meanwhile_is_not_accepted() {
    let (shelf, library) = held().await;
    shelf.pass().await;
    let found = nirvana(&shelf, library).await;
    shelf.catalogue.artists_asked();
    shelf.catalogue.close();

    let services = shelf.state.services.clone();
    let owner = shelf.owner;
    let accepting = tokio::spawn(async move {
        services
            .accept_enrichment_artist(owner, library, found.artist_id, &mbid(NIRVANA))
            .await
    });
    shelf.catalogue.wait_until_an_artist_is_asked().await;
    sqlx::query("UPDATE artist SET musicbrainz_id = ? WHERE name = 'Nirvana'")
        .bind(mbid(NAMESAKE))
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    shelf.catalogue.open();
    let accepted = accepting.await.unwrap();

    assert!(matches!(accepted, Err(ReviewError::Moved)), "{accepted:?}");
    assert_eq!(
        nirvana(&shelf, library).await.state,
        ArtistDecisionState::Pending
    );
}
