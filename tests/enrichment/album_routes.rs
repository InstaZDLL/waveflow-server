//! The routes of RFC-032's preview: who reaches them, what they refuse, and
//! what they answer. Over the fixtures of `album_fixtures`.

use super::album_fixtures::{instance, release, Record, Shelf};
use super::*;

use uuid::Uuid;
use waveflow_server::auth::authentication::now_ms;
use waveflow_server::storage::database::LibraryRole;

const TITLES: &[&str] = &["In Bloom", "Lithium", "Polly"];

fn record(title: &str) -> Record<'_> {
    Record {
        title,
        artist: "Nirvana",
        tagged: None,
        titles: TITLES,
    }
}

impl Shelf {
    pub(super) async fn call(
        &self,
        method: &str,
        path: &str,
        token: &str,
        body: Option<serde_json::Value>,
    ) -> (StatusCode, serde_json::Value) {
        let router = waveflow_server::app(&self.config, self.state.clone());
        let response = support::send_json(&router, method, path, token, body).await;
        let status = response.status();
        let text = support::body_text(response).await;
        (status, serde_json::from_str(&text).unwrap_or_default())
    }

    /// An account with `role` in the library, or none.
    pub(super) async fn somebody(
        &self,
        name: &str,
        library: Uuid,
        role: Option<LibraryRole>,
    ) -> String {
        let (id, token) = support::admin_with_api_token(&self.state, name).await;
        if let Some(role) = role {
            self.state
                .db
                .add_library_member(self.owner, library, id, role, now_ms())
                .await
                .unwrap();
        }
        token
    }
}

/// Decision 9: owners and managers, and anyone else is told the library does
/// not exist, an administrator of the instance included.
#[tokio::test]
async fn only_an_owner_or_a_manager_reaches_the_enrichment() {
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &[record("Nevermind")]).await;
    let manager = shelf
        .somebody("manager", library, Some(LibraryRole::Manager))
        .await;
    let listener = shelf
        .somebody("listener", library, Some(LibraryRole::Listener))
        .await;
    let stranger = shelf.somebody("stranger", library, None).await;
    let root = format!("/api/v2/libraries/{library}/enrichment");
    let enable = serde_json::json!({ "enabled": true });
    for (method, path, body, expected) in [
        ("GET", root.clone(), None, StatusCode::OK),
        ("PATCH", root.clone(), Some(enable), StatusCode::OK),
        ("POST", format!("{root}/run"), None, StatusCode::ACCEPTED),
        ("GET", format!("{root}/albums"), None, StatusCode::OK),
    ] {
        for outsider in [&listener, &stranger] {
            let (status, _) = shelf.call(method, &path, outsider, body.clone()).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
        }
        let (status, _) = shelf.call(method, &path, "nobody", body.clone()).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{method} {path}");
        let (status, answer) = shelf.call(method, &path, &manager, body).await;
        assert_eq!(status, expected, "{method} {path}: {answer}");
    }
}

/// Enrolling and asking for a pass are refused while a switch is off; taking
/// a library out never is.
#[tokio::test]
async fn a_switch_that_is_off_refuses_to_ask_and_never_to_leave() {
    let off = instance(false, true).await;
    let library = off.library("shelf", &[record("Nevermind")]).await;
    let root = format!("/api/v2/libraries/{library}/enrichment");
    let set = |enabled: bool| Some(serde_json::json!({ "enabled": enabled }));
    let (status, answer) = off.call("PATCH", &root, &off.token, set(true)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["code"], "enrichment_off");
    sqlx::query("UPDATE library SET enrich = 1")
        .execute(off.state.db.pool())
        .await
        .unwrap();
    let (status, answer) = off
        .call("POST", &format!("{root}/run"), &off.token, None)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["code"], "enrichment_off");
    let (status, answer) = off.call("PATCH", &root, &off.token, set(false)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (&answer["available"], &answer["enabled"]),
        (&false.into(), &false.into())
    );

    let on = instance(true, false).await;
    let library = on.library("shelf", &[record("Nevermind")]).await;
    let root = format!("/api/v2/libraries/{library}/enrichment");
    let run = format!("{root}/run");
    let (status, answer) = on.call("POST", &run, &on.token, None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(answer["code"], "enrichment_off");
    // Said twice, it is recorded once.
    for _ in 0..2 {
        let (status, _) = on.call("PATCH", &root, &on.token, set(true)).await;
        assert_eq!(status, StatusCode::OK);
    }
    let audited: Vec<String> = sqlx::query_scalar(
        "SELECT details_json FROM audit_event WHERE kind = 'library.enrichment_set' \
         AND subject_id = ?",
    )
    .bind(library.to_string())
    .fetch_all(on.state.db.pool())
    .await
    .unwrap();
    assert_eq!(audited, [r#"{"enabled":true}"#]);
    let (status, _) = on.call("POST", &run, &on.token, None).await;
    assert_eq!(status, StatusCode::ACCEPTED);
}

#[tokio::test]
async fn the_status_counts_and_the_albums_page_by_state() {
    let shelf = instance(true, false).await;
    shelf
        .catalogue
        .knows(release(1, "Nevermind", "Nirvana", TITLES));
    let library = shelf
        .library(
            "shelf",
            &[record("Nevermind"), record("Unknown"), record("Lost")],
        )
        .await;
    shelf.enrol(library).await;
    let root = format!("/api/v2/libraries/{library}/enrichment");
    let albums = format!("{root}/albums");
    let (_, before) = shelf.call("GET", &root, &shelf.token, None).await;
    assert_eq!(before["albums"]["undecided"], 3);
    // Enrolling asked for a pass, and none has begun.
    assert_eq!(before["queued"], true);
    shelf.pass().await;
    let (_, mut status) = shelf.call("GET", &root, &shelf.token, None).await;
    assert!(status["albums"]["confident_as_of"].take().is_i64());
    assert_eq!(
        status,
        serde_json::json!({
            "available": true,
            "enabled": true,
            "fields": ["genres", "dates", "covers", "credits"],
            "auto_apply": false,
            "running": false,
            "queued": false,
            "pass_started_at": null,
            "unreachable": false,
            "albums": {
                "total": 3, "undecided": 0, "applied": 0, "confident": 1, "confident_as_of": null, "accepting": 0, "pending": 0,
                "rejected": 0, "no_match": 2,
            },
            // One artist, which this MusicBrainz has no record of.
            "artists": {
                "total": 1, "undecided": 0, "pending": 0, "credited": 0, "credited_token": null,
                "accepted": 0,
                "rejected": 0, "no_match": 1,
            },
        })
    );

    let page = |query: &str| format!("{albums}?{query}");
    let (_, confident) = shelf
        .call("GET", &page("state=confident"), &shelf.token, None)
        .await;
    assert_eq!(confident.as_array().unwrap().len(), 1);
    assert_eq!(confident[0]["title"], "Nevermind");
    assert_eq!(confident[0]["state"], "confident");
    assert_eq!(
        confident[0]["release"]["original_release_date"],
        "1991-09-24"
    );
    let (_, first) = shelf
        .call("GET", &page("state=no_match&limit=1"), &shelf.token, None)
        .await;
    let (_, second) = shelf
        .call(
            "GET",
            &page("state=no_match&limit=1&offset=1"),
            &shelf.token,
            None,
        )
        .await;
    assert_eq!(first.as_array().unwrap().len(), 1);
    assert_eq!(second.as_array().unwrap().len(), 1);
    assert_ne!(first[0]["album_id"], second[0]["album_id"]);
    assert!(first[0]["release"].is_null());
    for refused in ["state=maybe", "limit=0"] {
        let (status, _) = shelf.call("GET", &page(refused), &shelf.token, None).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    }

    // An album whose files are gone is in no list, here as elsewhere.
    sqlx::query("UPDATE track SET is_available = 0 WHERE album_title = 'Nevermind'")
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    let (_, status) = shelf.call("GET", &root, &shelf.token, None).await;
    assert_eq!(
        (&status["albums"]["total"], &status["albums"]["confident"]),
        (&2.into(), &0.into())
    );
    let (_, confident) = shelf
        .call("GET", &page("state=confident"), &shelf.token, None)
        .await;
    assert_eq!(confident, serde_json::json!([]));
}
