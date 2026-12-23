//! The one value the Subsonic façade gains from a match (RFC-032 decision
//! 10): `getAlbumInfo` and `getAlbumInfo2` answer the release of an applied
//! decision when the files name none. No element and no attribute is added,
//! and `getAlbum` keeps saying what the files say.

use super::album_fills::Crate;
use super::album_fixtures::mbid;
use super::*;

use waveflow_server::config::MusicBrainzFields;
use waveflow_server::services::AlbumDecisionState;
use waveflow_server::storage::database::LibraryRole;

const METHODS: [(&str, &str); 2] = [
    ("getAlbumInfo", "albumInfo"),
    ("getAlbumInfo2", "albumInfo2"),
];

/// What both methods answer for the album, which must be the same thing.
async fn release(held: &Crate, key: &str) -> Option<String> {
    let router = waveflow_server::app(&held.shelf.config, held.shelf.state.clone());
    let id = format!("&id={}", held.album().await);
    let mut answers = Vec::new();
    for (method, container) in METHODS {
        let body = support::subsonic_json(&router, method, key, &id).await;
        let info = &body["subsonic-response"];
        assert_eq!(info["status"], "ok", "{method}: {body}");
        let members: Vec<_> = info[container].as_object().unwrap().keys().collect();
        assert!(
            members.iter().all(|member| *member == "musicBrainzId"),
            "{method} answers nothing new: {members:?}"
        );
        // Omitted, not null: the element is there with its text or not at all.
        answers.push(info[container].get("musicBrainzId").map(|id| {
            id.as_str()
                .unwrap_or_else(|| panic!("{method} answers a string: {id}"))
                .to_owned()
        }));
    }
    assert_eq!(answers[0], answers[1]);
    answers.remove(0)
}

/// What `getAlbum` says of the release: the files' word, present and empty
/// when they have none.
async fn tagged(held: &Crate, key: &str) -> serde_json::Value {
    let router = waveflow_server::app(&held.shelf.config, held.shelf.state.clone());
    let id = format!("&id={}", held.album().await);
    let body = support::subsonic_json(&router, "getAlbum", key, &id).await;
    body["subsonic-response"]["album"]["musicBrainzId"].clone()
}

#[tokio::test]
async fn an_applied_release_is_answered_and_no_other() {
    let held = Crate::filling(MusicBrainzFields::ALL, false).await;
    let key = subsonic_key(&held.shelf.state, held.shelf.owner).await;
    assert_eq!(release(&held, &key).await, None);

    // Found, and waiting for a manager: nobody's answer yet.
    held.shelf.pass().await;
    assert_eq!(held.state().await, AlbumDecisionState::Confident);
    assert_eq!(release(&held, &key).await, None);

    held.accept().await;
    assert_eq!(release(&held, &key).await, Some(mbid(1)));
    assert_eq!(tagged(&held, &key).await, "", "the files still name none");

    held.undo().await;
    assert_eq!(release(&held, &key).await, None);
}

/// What a match gave stays until someone takes it back: neither leaving the
/// enrichment nor turning it off for the instance withdraws the release.
#[tokio::test]
async fn the_release_outlives_the_enrolment_and_the_switch() {
    let mut held = Crate::filling(MusicBrainzFields::ALL, false).await;
    let key = subsonic_key(&held.shelf.state, held.shelf.owner).await;
    held.accept().await;

    let services = &held.shelf.state.services;
    services
        .set_library_enrichment(held.shelf.owner, held.library, false)
        .await
        .unwrap();
    assert_eq!(release(&held, &key).await, Some(mbid(1)));

    held.shelf
        .restart(|config| config.musicbrainz.enabled = false)
        .await;
    assert_eq!(release(&held, &key).await, Some(mbid(1)));
}

/// An applied album its release no longer fits waits again with what it was
/// given, and while it waits the release in doubt is not answered.
#[tokio::test]
async fn an_applied_album_that_waits_again_answers_no_release() {
    let held = Crate::filling(MusicBrainzFields::ALL, true).await;
    let key = subsonic_key(&held.shelf.state, held.shelf.owner).await;
    held.shelf.pass().await;
    assert_eq!(release(&held, &key).await, Some(mbid(1)));

    let polly = held.shelf.track("Polly").await;
    held.shelf.retitle(polly, "Something else entirely").await;
    held.shelf.pass().await;
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.state, AlbumDecisionState::Pending);
    assert!(album.filled && album.release.is_some());
    assert_eq!(release(&held, &key).await, None);
}

/// The files come first, here as wherever a match fills a gap.
#[tokio::test]
async fn the_release_the_files_name_is_answered_before_the_applied_one() {
    let held = Crate::filling(MusicBrainzFields::ALL, false).await;
    let key = subsonic_key(&held.shelf.state, held.shelf.owner).await;
    held.accept().await;
    sqlx::query("UPDATE album SET musicbrainz_id = ?")
        .bind(mbid(7))
        .execute(held.shelf.state.db.pool())
        .await
        .unwrap();
    assert_eq!(release(&held, &key).await, Some(mbid(7)));
    assert_eq!(tagged(&held, &key).await, mbid(7));
}

/// A listener of the library is answered as its owner is, and an account
/// outside it learns nothing, of the album or of its release.
#[tokio::test]
async fn the_release_is_a_members_to_read() {
    let held = Crate::filling(MusicBrainzFields::ALL, false).await;
    held.accept().await;
    let state = &held.shelf.state;
    let album = held.album().await;

    let listener = account(state, "listener").await;
    state
        .db
        .add_library_member(
            held.shelf.owner,
            held.library,
            listener,
            LibraryRole::Listener,
            waveflow_server::auth::authentication::now_ms(),
        )
        .await
        .unwrap();
    let key = subsonic_key(state, listener).await;
    assert_eq!(release(&held, &key).await, Some(mbid(1)));

    let stranger = account(state, "stranger").await;
    let read = state.services.album_applied_release(stranger, album).await;
    assert_eq!(read.unwrap(), None);
    let key = subsonic_key(state, stranger).await;
    let router = waveflow_server::app(&held.shelf.config, state.clone());
    for (method, _) in METHODS {
        let body = support::subsonic_json(&router, method, &key, &format!("&id={album}")).await;
        assert_eq!(body["subsonic-response"]["error"]["code"], 70, "{method}");
    }
}

/// An album whose files are all away is read by nobody, and neither is the
/// release it was given.
#[tokio::test]
async fn an_album_that_is_away_answers_no_release() {
    let held = Crate::filling(MusicBrainzFields::ALL, false).await;
    held.accept().await;
    let album = held.album().await;
    let services = &held.shelf.state.services;
    let read = services
        .album_applied_release(held.shelf.owner, album)
        .await;
    assert_eq!(read.unwrap(), Some(mbid(1)));
    sqlx::query("UPDATE track SET is_available = 0")
        .execute(held.shelf.state.db.pool())
        .await
        .unwrap();
    let read = services
        .album_applied_release(held.shelf.owner, album)
        .await;
    assert_eq!(read.unwrap(), None);
}
