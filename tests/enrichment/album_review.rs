//! What a library's owner and managers decide of a match (RFC-032 decisions 9
//! and 10): who may, what is refused and why, and what becomes of an album
//! accepted with the others. Over the fixtures of `album_fixtures`.

use super::album_fixtures::{instance, instance_set, mbid, nevermind, release, Record, Shelf};
use super::*;

use uuid::Uuid;
use waveflow_server::services::{AlbumDecisionState, CatalogueQuery, EnrichmentPass};
use waveflow_server::storage::database::LibraryRole;

const TITLES: &[&str] = &["In Bloom", "Lithium", "Polly"];

fn titled(title: &'static str) -> Record<'static> {
    Record {
        title,
        ..nevermind()
    }
}

impl Shelf {
    /// Asks for `act` on an album, as `token`.
    async fn act(
        &self,
        token: &str,
        library: Uuid,
        title: &str,
        act: &str,
    ) -> (StatusCode, serde_json::Value) {
        let id: String =
            sqlx::query_scalar("SELECT id FROM album WHERE library_id = ? AND title = ?")
                .bind(library.to_string())
                .bind(title)
                .fetch_one(self.state.db.pool())
                .await
                .unwrap();
        let path = format!("/api/v2/libraries/{library}/enrichment/albums/{id}/{act}");
        let release: Option<String> = sqlx::query_scalar(
            "SELECT release_id FROM musicbrainz_album_decision WHERE album_id = ?",
        )
        .bind(&id)
        .fetch_optional(self.state.db.pool())
        .await
        .unwrap()
        .flatten();
        let body = (act != "retry")
            .then(|| serde_json::json!({ "release_id": release.unwrap_or_else(|| mbid(9)) }));
        self.call("POST", &path, token, body).await
    }

    /// Accepts every confident album, as the status has them now.
    async fn accept_all(&self, library: Uuid) -> (StatusCode, serde_json::Value) {
        let services = &self.state.services;
        let status = services
            .enrichment_status(self.owner, library)
            .await
            .unwrap();
        let as_of = status.albums.confident_as_of.unwrap_or(0);
        self.accept_as_of(library, as_of).await
    }

    async fn accept_as_of(&self, library: Uuid, as_of: i64) -> (StatusCode, serde_json::Value) {
        let path = format!("/api/v2/libraries/{library}/enrichment/albums/accept-confident");
        let body = serde_json::json!({ "as_of": as_of });
        self.call("POST", &path, &self.token, Some(body)).await
    }

    async fn genres(&self, title: &str) -> Vec<Option<String>> {
        sqlx::query_scalar(
            "SELECT DISTINCT genre_display FROM track WHERE album_title = ? ORDER BY 1",
        )
        .bind(title)
        .fetch_all(self.state.db.pool())
        .await
        .unwrap()
    }
}

fn refused(answer: &(StatusCode, serde_json::Value)) -> (StatusCode, &str) {
    (answer.0, answer.1["code"].as_str().unwrap_or_default())
}

#[tokio::test]
async fn only_an_owner_or_a_manager_decides() {
    let shelf = instance(true, false).await;
    shelf
        .catalogue
        .knows(release(1, "Nevermind", "Nirvana", TITLES));
    let library = shelf.library("shelf", &[nevermind()]).await;
    let other = shelf.library("other", &[]).await;
    shelf.enrol(library).await;
    shelf.enrol(other).await;
    shelf.pass().await;
    let role = |role| (library, Some(role));
    let (at, as_listener) = role(LibraryRole::Listener);
    let listener = shelf.somebody("listener", at, as_listener).await;
    let (at, as_manager) = role(LibraryRole::Manager);
    let manager = shelf.somebody("manager", at, as_manager).await;
    let stranger = shelf.somebody("stranger", library, None).await;
    let album = shelf.decision(library, "Nevermind").await.album_id;
    shelf.catalogue.asked();
    for act in ["accept", "reject", "undo", "retry"] {
        for outsider in [&listener, &stranger] {
            let answer = shelf.act(outsider, library, "Nevermind", act).await;
            assert_eq!(answer.0, StatusCode::NOT_FOUND, "{act}");
        }
        // An album of another library is not found in this one, by its owner.
        let path = format!("/api/v2/libraries/{other}/enrichment/albums/{album}/{act}");
        let body = (act != "retry").then(|| serde_json::json!({ "release_id": mbid(1) }));
        let (status, _) = shelf.call("POST", &path, &shelf.token, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{act}");
    }
    let path = format!("/api/v2/libraries/{library}/enrichment/albums/accept-confident");
    for outsider in [&listener, &stranger] {
        let body = Some(serde_json::json!({ "as_of": 0 }));
        let (status, _) = shelf.call("POST", &path, outsider, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    assert!(shelf.catalogue.asked().is_empty());
    assert_eq!(
        shelf.decision(library, "Nevermind").await.state,
        AlbumDecisionState::Confident
    );

    let (status, album) = shelf.act(&manager, library, "Nevermind", "accept").await;
    assert_eq!(status, StatusCode::OK, "{album}");
    assert_eq!(album["state"], "applied");
    assert_eq!(album["filled"], true);
    assert_eq!(album["year"], 1991);
    assert!(album["decided_at"].is_i64());
    // Accepting asks for the release once more, and for nothing else.
    assert_eq!(shelf.catalogue.asked(), [format!("/release/{}", mbid(1))]);
    let by: String = sqlx::query_scalar("SELECT decided_by FROM musicbrainz_album_decision")
        .fetch_one(shelf.state.db.pool())
        .await
        .unwrap();
    assert_ne!(by, shelf.owner.to_string());
}

/// Each act applies to the states it is for, and says so of the others.
#[tokio::test]
async fn an_act_that_does_not_apply_changes_nothing() {
    let shelf = instance(true, false).await;
    shelf
        .catalogue
        .knows(release(1, "Nevermind", "Nirvana", TITLES));
    let library = shelf
        .library("shelf", &[nevermind(), titled("Unknown")])
        .await;
    let conflict = |code| (StatusCode::CONFLICT, code);
    let token = shelf.token.clone();
    shelf.enrol(library).await;
    for act in ["accept", "reject", "undo", "retry"] {
        let answer = shelf.act(&token, library, "Nevermind", act).await;
        assert_eq!(
            refused(&answer),
            conflict("enrichment_not_waiting"),
            "{act}"
        );
    }
    shelf.pass().await;
    for (title, act) in [
        ("Nevermind", "undo"),
        ("Unknown", "accept"),
        ("Unknown", "reject"),
        ("Unknown", "undo"),
    ] {
        let answer = shelf.act(&token, library, title, act).await;
        assert_eq!(
            refused(&answer),
            conflict("enrichment_not_waiting"),
            "{act}"
        );
    }
    let (status, album) = shelf.act(&token, library, "Nevermind", "reject").await;
    assert_eq!(
        (status, &album["state"]),
        (StatusCode::OK, &"rejected".into())
    );
    // Someone who changes their mind.
    let (status, album) = shelf.act(&token, library, "Nevermind", "accept").await;
    assert_eq!(
        (status, &album["state"]),
        (StatusCode::OK, &"applied".into())
    );
    for act in ["accept", "reject"] {
        let answer = shelf.act(&token, library, "Nevermind", act).await;
        assert_eq!(
            refused(&answer),
            conflict("enrichment_not_waiting"),
            "{act}"
        );
    }

    // Out of the enrichment, what would ask is refused and nothing else is.
    shelf
        .state
        .services
        .set_library_enrichment(shelf.owner, library, false)
        .await
        .unwrap();
    for act in ["accept", "retry"] {
        let answer = shelf.act(&token, library, "Nevermind", act).await;
        assert_eq!(refused(&answer), conflict("enrichment_off"), "{act}");
    }
    let answer = shelf.accept_all(library).await;
    assert_eq!(refused(&answer), conflict("enrichment_off"));
    assert_ne!(shelf.genres("Nevermind").await, [None]);
    let (status, album) = shelf.act(&token, library, "Nevermind", "undo").await;
    assert_eq!(
        (status, &album["state"]),
        (StatusCode::OK, &"rejected".into())
    );
    assert_eq!(shelf.genres("Nevermind").await, [None]);
}

/// The release someone decides on is the one they were shown. Another come to
/// since is not applied, refused or undone in its place, and nothing is asked.
#[tokio::test]
async fn only_the_release_that_was_shown_is_decided_on() {
    let shelf = instance(true, false).await;
    shelf
        .catalogue
        .knows(release(1, "Nevermind", "Nirvana", TITLES));
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    shelf.pass().await;
    let album = shelf.decision(library, "Nevermind").await.album_id;
    shelf.catalogue.asked();
    let on_another = |act: &str| {
        let path = format!("/api/v2/libraries/{library}/enrichment/albums/{album}/{act}");
        let body = serde_json::json!({ "release_id": mbid(2) });
        let shelf = &shelf;
        async move { shelf.call("POST", &path, &shelf.token, Some(body)).await }
    };
    let moved = (StatusCode::CONFLICT, "enrichment_moved");
    for act in ["accept", "reject"] {
        assert_eq!(refused(&on_another(act).await), moved, "{act}");
    }
    assert!(shelf.catalogue.asked().is_empty());
    let state = shelf.decision(library, "Nevermind").await.state;
    assert_eq!(state, AlbumDecisionState::Confident);
    let token = shelf.token.clone();
    shelf.act(&token, library, "Nevermind", "accept").await;
    assert_eq!(refused(&on_another("undo").await), moved);
    assert_ne!(shelf.genres("Nevermind").await, [None]);
}

/// Accepting them together covers the albums that were counted, as they were
/// counted: not one decided since, nor one whose files are all away.
#[tokio::test]
async fn accepting_together_covers_what_was_shown() {
    let shelf = instance(true, false).await;
    for (n, title) in [(1, "Nevermind"), (2, "Bleach"), (3, "Incesticide")] {
        shelf.catalogue.knows(release(n, title, "Nirvana", TITLES));
    }
    let library = shelf
        .library("shelf", &[nevermind(), titled("Bleach")])
        .await;
    shelf.enrol(library).await;
    shelf.pass().await;
    let services = &shelf.state.services;
    let status = || services.enrichment_status(shelf.owner, library);
    let shown = status().await.unwrap().albums.confident_as_of.unwrap();
    let away = |title: &'static str, there: bool| {
        sqlx::query("UPDATE track SET is_available = ? WHERE album_title = ?")
            .bind(there)
            .bind(title)
            .execute(shelf.state.db.pool())
    };
    away("Bleach", false).await.unwrap();
    // Found after the page was read, whatever the clock's grain.
    tokio::time::sleep(Duration::from_millis(5)).await;
    for (number, title) in (1..).zip(TITLES) {
        shelf
            .add(library, &titled("Incesticide"), title, number)
            .await;
    }
    assert_eq!(shelf.pass().await.confident, 1);
    let (status_code, answer) = shelf.accept_as_of(library, shown).await;
    assert_eq!(status_code, StatusCode::ACCEPTED);
    assert_eq!(answer["albums"]["accepting"], 1);
    away("Bleach", true).await.unwrap();
    assert_eq!(status().await.unwrap().albums.accepting, 1);
    assert_eq!(shelf.pass().await.applied, 1);
    assert_ne!(shelf.genres("Nevermind").await, [None]);
    for title in ["Bleach", "Incesticide"] {
        assert_eq!(shelf.genres(title).await, [None], "{title}");
        let state = shelf.decision(library, title).await.state;
        assert_eq!(state, AlbumDecisionState::Confident, "{title}");
    }
}

/// Nothing is written of a release that cannot be read again, that no longer
/// has any of the tracks, or of an album that changed while it was being asked.
#[tokio::test]
async fn accepting_writes_only_what_musicbrainz_says_now() {
    let shelf = instance(true, false).await;
    let found = release(1, "Nevermind", "Nirvana", TITLES);
    shelf.catalogue.knows(found.clone());
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    shelf.pass().await;
    let token = shelf.token.clone();

    shelf.catalogue.fail("/release/", 500);
    let answer = shelf.act(&token, library, "Nevermind", "accept").await;
    assert_eq!(answer.0, StatusCode::SERVICE_UNAVAILABLE);
    shelf.catalogue.failing.lock().unwrap().clear();

    shelf.catalogue.forget();
    let unfit = (StatusCode::CONFLICT, "enrichment_unfit");
    let answer = shelf.act(&token, library, "Nevermind", "accept").await;
    assert_eq!(refused(&answer), unfit);
    let others = ["Zzyzx Road", "Qwerty", "Wholly unlike"];
    let mut emptied = release(1, "Nevermind", "Nirvana", &others);
    for (index, track) in emptied["media"][0]["tracks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        track["length"] = serde_json::json!(900_000);
        track["position"] = serde_json::json!(index + 20);
    }
    shelf.catalogue.knows(emptied);
    let answer = shelf.act(&token, library, "Nevermind", "accept").await;
    assert_eq!(refused(&answer), unfit);
    assert_eq!(shelf.genres("Nevermind").await, [None]);
    assert_eq!(
        shelf.decision(library, "Nevermind").await.state,
        AlbumDecisionState::Confident
    );

    // What it says now is what is filled, not what the review showed.
    shelf.catalogue.forget();
    let mut corrected = found;
    corrected["release-group"]["genres"] = serde_json::json!([{"name": "punk", "count": 3}]);
    shelf.catalogue.knows(corrected);
    shelf.catalogue.asked();
    shelf.catalogue.close();
    let accepting = shelf.act(&token, library, "Nevermind", "accept");
    let moving = async {
        shelf.catalogue.wait_until_asked().await;
        let polly = shelf.track("Polly").await;
        shelf.retitle(polly, "Pollly").await;
        shelf.catalogue.open();
    };
    let (answer, ()) = tokio::join!(accepting, moving);
    assert_eq!(refused(&answer), (StatusCode::CONFLICT, "enrichment_moved"));
    assert_eq!(shelf.genres("Nevermind").await, [None]);
    let (status, _) = shelf.act(&token, library, "Nevermind", "accept").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shelf.genres("Nevermind").await, [Some("Punk".into())]);
}

/// A manager who is one no more by the time MusicBrainz answers decides
/// nothing, nor one whose account was disabled, which keeps its role.
#[tokio::test]
async fn a_right_withdrawn_meanwhile_decides_nothing() {
    for withdrawn in [
        "UPDATE library_member SET role = 'listener' WHERE role = 'manager'",
        "UPDATE account SET disabled = 1 WHERE username = 'manager'",
    ] {
        let shelf = instance(true, false).await;
        shelf
            .catalogue
            .knows(release(1, "Nevermind", "Nirvana", TITLES));
        let library = shelf.library("shelf", &[nevermind()]).await;
        shelf.enrol(library).await;
        shelf.pass().await;
        let role = Some(LibraryRole::Manager);
        let manager = shelf.somebody("manager", library, role).await;
        shelf.catalogue.asked();
        shelf.catalogue.close();
        let accepting = shelf.act(&manager, library, "Nevermind", "accept");
        let withdrawing = async {
            shelf.catalogue.wait_until_asked().await;
            let changed = sqlx::query(withdrawn)
                .execute(shelf.state.db.pool())
                .await
                .unwrap();
            assert_eq!(changed.rows_affected(), 1, "{withdrawn}");
            shelf.catalogue.open();
        };
        let (answer, ()) = tokio::join!(accepting, withdrawing);
        assert_eq!(answer.0, StatusCode::NOT_FOUND, "{withdrawn}");
        assert_eq!(shelf.genres("Nevermind").await, [None]);
        let album = shelf.decision(library, "Nevermind").await;
        assert_eq!(album.state, AlbumDecisionState::Confident);
    }
}

/// An accept waits on MusicBrainz longer than other requests may take, as a
/// job's approval does: it is answered once it is done, not cut short.
#[tokio::test]
async fn an_accept_outlasts_the_ordinary_timeout() {
    let shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.request_timeout = Duration::from_millis(200);
    })
    .await;
    shelf
        .catalogue
        .knows(release(1, "Nevermind", "Nirvana", TITLES));
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    shelf.pass().await;
    shelf.catalogue.asked();
    shelf.catalogue.close();
    let token = shelf.token.clone();
    let accepting = shelf.act(&token, library, "Nevermind", "accept");
    let answering = async {
        shelf.catalogue.wait_until_asked().await;
        tokio::time::sleep(Duration::from_millis(600)).await;
        shelf.catalogue.open();
    };
    let ((status, album), ()) = tokio::join!(accepting, answering);
    assert_eq!(
        (status, &album["state"]),
        (StatusCode::OK, &"applied".into())
    );
}

/// Files can name a release that MusicBrainz has merged into another. It is
/// theirs all the same when it is accepted, whatever its title says.
#[tokio::test]
async fn a_merged_release_the_files_name_is_accepted_as_theirs() {
    let shelf = instance(true, false).await;
    let mut merged = release(2, "MTV Unplugged", "Various", TITLES);
    merged["answers-to"] = serde_json::json!(mbid(1));
    shelf.catalogue.knows(merged);
    let named = Record {
        tagged: Some(mbid(1)),
        ..nevermind()
    };
    let library = shelf.library("shelf", &[named]).await;
    shelf.enrol(library).await;
    assert_eq!(shelf.pass().await.confident, 1);
    shelf.accept_all(library).await;
    assert_eq!(shelf.pass().await.applied, 1);
    let token = shelf.token.clone();
    shelf.act(&token, library, "Nevermind", "undo").await;
    let (status, album) = shelf.act(&token, library, "Nevermind", "accept").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(album["named_by_files"], true);
}

/// One account takes one place in the queue everybody shares, however many
/// albums it accepts at once, and its searches of the catalogue do not wait
/// behind them.
#[tokio::test]
async fn an_account_accepts_one_album_at_a_time() {
    let shelf = instance(true, false).await;
    for (n, title) in [(1, "Nevermind"), (2, "Bleach")] {
        shelf.catalogue.knows(release(n, title, "Nirvana", TITLES));
    }
    let library = shelf
        .library("shelf", &[nevermind(), titled("Bleach")])
        .await;
    shelf.enrol(library).await;
    shelf.pass().await;
    shelf.catalogue.asked();
    shelf.catalogue.close();
    let token = shelf.token.clone();
    let first = shelf.act(&token, library, "Nevermind", "accept");
    let second = shelf.act(&token, library, "Bleach", "accept");
    let watching = async {
        shelf.catalogue.wait_until_asked().await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let asked = shelf.catalogue.asked();
        let services = shelf.state.services.clone();
        let owner = shelf.owner;
        let query = CatalogueQuery {
            title: "Nevermind".into(),
            artist: None,
            release_group_mbid: None,
            limit: None,
        };
        let searching =
            tokio::spawn(async move { services.search_catalogue(owner, query).await.is_ok() });
        shelf.catalogue.wait_until_asked().await;
        let searched = shelf.catalogue.asked();
        shelf.catalogue.open();
        assert!(searching.await.unwrap());
        (asked, searched)
    };
    let (first, second, (asked, searched)) = tokio::join!(first, second, watching);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(searched[0].contains("Nevermind"), "{searched:?}");
    assert_eq!((first.0, second.0), (StatusCode::OK, StatusCode::OK));
}

/// Accepted together, the confident albums are applied by the pass, before the
/// ones it has never seen; a doubtful one is not, nor one that is no longer
/// sure by the time its turn comes.
#[tokio::test]
async fn accepting_every_confident_album_is_the_passes_work() {
    let shelf = instance(true, false).await;
    for (n, title) in [(1, "Nevermind"), (2, "Bleach"), (3, "Incesticide")] {
        shelf.catalogue.knows(release(n, title, "Nirvana", TITLES));
    }
    let doubtful = Record {
        title: "Incesticide",
        titles: &["In Bloom", "Lithuania", "Poland"],
        ..nevermind()
    };
    let library = shelf
        .library("shelf", &[nevermind(), titled("Bleach"), doubtful])
        .await;
    shelf.enrol(library).await;
    let pass = shelf.pass().await;
    assert_eq!((pass.confident, pass.pending), (2, 1));

    let (status, answer) = shelf.accept_all(library).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(answer["albums"]["accepting"], 2);
    assert_eq!(answer["queued"], true);
    assert_eq!(answer["albums"]["confident"], 2);
    assert_eq!(shelf.genres("Nevermind").await, [None]);
    assert!(shelf.decision(library, "Bleach").await.accepting);

    // Since then, one release lost two of the tracks.
    shelf.catalogue.forget();
    shelf
        .catalogue
        .knows(release(1, "Nevermind", "Nirvana", TITLES));
    let cut = release(2, "Bleach", "Nirvana", &["In Bloom"]);
    shelf.catalogue.knows(cut);
    shelf.add(library, &titled("Unseen"), "Silence", 1).await;
    shelf.catalogue.asked();
    let pass = shelf.pass().await;
    assert_eq!(
        pass,
        EnrichmentPass {
            applied: 1,
            pending: 1,
            no_match: 1,
            ..EnrichmentPass::default()
        }
    );
    let asked = shelf.catalogue.asked();
    assert_eq!(
        asked[..2],
        [
            format!("/release/{}", mbid(1)),
            format!("/release/{}", mbid(2))
        ],
        "{asked:?}"
    );
    let applied = shelf.decision(library, "Nevermind").await;
    assert_eq!(applied.state, AlbumDecisionState::Applied);
    assert!(applied.filled && !applied.accepting);
    let lost = shelf.decision(library, "Bleach").await;
    assert_eq!(lost.state, AlbumDecisionState::Pending);
    assert_eq!(lost.pending_reason.as_deref(), Some("no_longer_confident"));
    assert!(!lost.accepting && !lost.filled);
    let untouched = shelf.decision(library, "Incesticide").await;
    assert_eq!(untouched.state, AlbumDecisionState::Pending);
    let by: String = sqlx::query_scalar(
        "SELECT decided_by FROM musicbrainz_album_decision WHERE state = 'applied'",
    )
    .fetch_one(shelf.state.db.pool())
    .await
    .unwrap();
    assert_eq!(by, shelf.owner.to_string());
    assert_eq!(shelf.pass().await, EnrichmentPass::default());
}

/// What was accepted is the release shown then: files that name another since
/// are not filled from it, and leaving forgets what was accepted for good.
#[tokio::test]
async fn an_acceptance_covers_one_release_and_one_consent() {
    let shelf = instance(true, false).await;
    for n in [1, 2] {
        let found = release(n, "Nevermind", "Nirvana", TITLES);
        shelf.catalogue.knows(found);
    }
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    shelf.pass().await;
    let first = shelf.decision(library, "Nevermind").await.release.unwrap();
    let other = if first.id == mbid(1) {
        mbid(2)
    } else {
        mbid(1)
    };
    shelf.accept_all(library).await;
    sqlx::query("UPDATE track SET musicbrainz_release_id = ?")
        .bind(&other)
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    let pass = shelf.pass().await;
    assert_eq!((pass.applied, pass.confident), (0, 1));
    let second = shelf.decision(library, "Nevermind").await;
    assert_eq!(second.release.unwrap().id, other);
    assert_eq!(shelf.genres("Nevermind").await, [None]);

    shelf.accept_all(library).await;
    for enabled in [false, true] {
        shelf
            .state
            .services
            .set_library_enrichment(shelf.owner, library, enabled)
            .await
            .unwrap();
    }
    assert!(!shelf.decision(library, "Nevermind").await.accepting);
    assert_eq!(shelf.pass().await, EnrichmentPass::default());
    assert_eq!(shelf.genres("Nevermind").await, [None]);
}

/// Looked at again, an album is a new one: what it was filled with goes, and
/// a release refused before may be found again.
#[tokio::test]
async fn retrying_forgets_the_decision_and_what_it_filled() {
    let shelf = instance(true, false).await;
    shelf
        .catalogue
        .knows(release(1, "Nevermind", "Nirvana", TITLES));
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    shelf.pass().await;
    let token = shelf.token.clone();
    for before in ["accept", "reject"] {
        shelf.act(&token, library, "Nevermind", before).await;
        let (status, _) = shelf.act(&token, library, "Nevermind", "retry").await;
        assert_eq!(status, StatusCode::ACCEPTED, "{before}");
        assert_eq!(shelf.genres("Nevermind").await, [None]);
        assert!(shelf.decisions(library).await.is_empty());
        assert_eq!(shelf.pass().await.confident, 1, "{before}");
    }
}
