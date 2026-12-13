//! The catalogue search (RFC-033, step 4): MusicBrainz asked through the
//! server, for a member who could ask for a record or a steward who could
//! choose its edition. Over the fixtures of `worker_jobs` and the fake
//! MusicBrainz of `worker_catalogue`.

use super::worker_catalogue::{found_json, release_json, track, Reply};
use super::worker_jobs::*;
use super::*;

use waveflow_server::remote::musicbrainz::MusicBrainz;

impl Jobs {
    async fn search(&self, token: &str, query: &str) -> axum::response::Response {
        send_json(
            &self.router,
            "GET",
            &format!("/api/v2/catalog-search/releases?{query}"),
            token,
            None,
        )
        .await
    }

    async fn edition(&self, token: &str, release: uuid::Uuid) -> axum::response::Response {
        send_json(
            &self.router,
            "GET",
            &format!("/api/v2/catalog-search/releases/{release}"),
            token,
            None,
        )
        .await
    }
}

#[tokio::test]
async fn a_steward_searches_the_catalogue_and_reads_an_edition() {
    let fx = jobs_fixture().await;
    let mut nameless = found_json(release(7), group(7), "Nameless");
    nameless["id"] = serde_json::json!("not-an-identifier");
    let mut groupless = found_json(release(8), group(8), "Groupless");
    groupless.as_object_mut().unwrap().remove("release-group");
    // Longer than anything passed on, in every field that has a bound.
    let mut long = found_json(release(3), group(3), &"t".repeat(300));
    long["status"] = serde_json::json!("s".repeat(80));
    long["track-count"] = serde_json::json!(-4);
    long["release-group"]["secondary-types"] =
        serde_json::json!((0..12).map(|n| format!("Kind {n}")).collect::<Vec<_>>());
    fx.catalogue.find(vec![
        found_json(release(1), group(1), "Fixture\u{0007} Album"),
        nameless,
        found_json(release(2), group(2), "Another"),
        groupless,
        long,
        found_json(release(4), group(2), "Another (Deluxe)"),
    ]);
    let found = fx
        .search(&fx.owner, "q=Fixture%20Album&artist=Fixture%20Artist")
        .await
        .assert_status(StatusCode::OK)
        .await;
    let releases = found["releases"].as_array().unwrap();
    // The four that can be asked for, in the order MusicBrainz gave.
    assert_eq!(releases.len(), 4, "{found}");
    // What MusicBrainz answered is cut to a length before it leaves.
    assert_eq!(releases[2]["title"].as_str().unwrap().len(), 200);
    assert_eq!(releases[2]["status"].as_str().unwrap().len(), 32);
    assert!(releases[2]["track_count"].is_null());
    assert_eq!(
        releases[2]["release_group"]["secondary_types"]
            .as_array()
            .unwrap()
            .len(),
        8
    );
    // The limit is MusicBrainz's, on what it lists: of its first three, one
    // cannot be asked for, and nothing is fetched to make up for it.
    let three = fx
        .search(&fx.owner, "q=Fixture&limit=3")
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(three["releases"].as_array().unwrap().len(), 2);
    assert_eq!(
        releases[0],
        serde_json::json!({
            "release_mbid": release(1),
            // One line, whatever the entry held.
            "title": "Fixture  Album",
            "artist": "Fixture Artist & Guest",
            "date": "1999-03-01",
            "country": "FR",
            "status": "Official",
            "track_count": 12,
            "release_group": {
                "release_group_mbid": group(1),
                "title": "Fixture  Album",
                "primary_type": "Album",
                "secondary_types": ["Live"],
                "first_release_date": "1998",
            },
        })
    );
    assert_eq!(releases[1]["release_mbid"], release(2).to_string());
    // Narrowed to the editions of one group, as an approver's list is.
    let narrowed = fx
        .search(&fx.owner, &format!("q=Fixture&release_group={}", group(2)))
        .await
        .assert_status(StatusCode::OK)
        .await;
    let releases = narrowed["releases"].as_array().unwrap();
    assert_eq!(releases.len(), 2);
    assert_eq!(releases[0]["release_mbid"], release(2).to_string());
    assert_eq!(releases[1]["release_mbid"], release(4).to_string());
    // The group is kept before the limit: its first edition is the third
    // release MusicBrainz lists, and asking for one still finds it.
    let one = fx
        .search(
            &fx.owner,
            &format!("q=Fixture&limit=1&release_group={}", group(2)),
        )
        .await
        .assert_status(StatusCode::OK)
        .await;
    let releases = one["releases"].as_array().unwrap();
    assert_eq!(releases.len(), 1);
    assert_eq!(releases[0]["release_mbid"], release(2).to_string());

    // One edition, with the tracklist an approval would freeze.
    let edition = fx
        .edition(&fx.owner, release(1))
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(edition["release_mbid"], release(1).to_string());
    assert_eq!(
        edition["release_group"]["release_group_mbid"],
        group(1).to_string()
    );
    assert_eq!(edition["artist"], "Fixture Artist & Guest");
    assert_eq!(edition["track_count"], 2);
    let tracks = edition["tracks"].as_array().unwrap();
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0]["track_mbid"], track(1).to_string());
    assert_eq!(tracks[0]["title"], "One");
    assert_eq!(tracks[1]["position"], 2);
    // A release MusicBrainz does not know.
    fx.edition(&fx.owner, uuid::Uuid::from_u128(0x9999))
        .await
        .assert_status(StatusCode::NOT_FOUND)
        .await;
    // One an approval would refuse is refused here too: no track at all, and
    // filed under no group.
    fx.catalogue.set(
        release(5),
        Reply::Release(release_json(release(5), group(5), &[])),
    );
    let mut groupless = release_json(release(6), group(6), &[]);
    groupless.as_object_mut().unwrap().remove("release-group");
    fx.catalogue.set(release(6), Reply::Release(groupless));
    for unusable in [release(5), release(6)] {
        fx.edition(&fx.owner, unusable)
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
            .await;
    }
}

#[tokio::test]
async fn the_catalogue_is_searched_only_for_somebody_who_could_act_on_it() {
    let fx = jobs_fixture().await;
    fx.catalogue
        .find(vec![found_json(release(1), group(1), "Fixture Album")]);
    let (_, stranger) = user_token(&fx.state, "jobs-stranger").await;
    // Another library lets releases be asked for; the listener is not of it.
    let (elsewhere_owner, elsewhere) = user_token(&fx.state, "jobs-elsewhere").await;
    let music = fx._dir.path().join("elsewhere-music");
    std::fs::create_dir_all(&music).unwrap();
    let other = fx
        .state
        .db
        .create_library(
            elsewhere_owner,
            "Elsewhere",
            &std::fs::canonicalize(&music).unwrap(),
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    send_json(
        &fx.router,
        "PUT",
        &format!("/api/v2/libraries/{other}/job-policies"),
        &elsewhere,
        Some(serde_json::json!({"policies": [{"kind": "acquire.release", "policy": "auto"}]})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    // A member of a library that lets nothing be asked for, and an account
    // of no library: the route is not there, and nothing is sent.
    fx.set_policy("off").await;
    let before = fx.catalogue.asked();
    for token in [&fx.listener, &stranger] {
        fx.search(token, "q=Fixture")
            .await
            .assert_status(StatusCode::NOT_FOUND)
            .await;
        // A query the server would refuse is answered no differently.
        fx.search(token, "q=Fixture&limit=0")
            .await
            .assert_status(StatusCode::NOT_FOUND)
            .await;
        fx.edition(token, release(1))
            .await
            .assert_status(StatusCode::NOT_FOUND)
            .await;
    }
    assert_eq!(fx.catalogue.asked(), before);
    // Its owner may still have a job to choose an edition for.
    fx.search(&fx.owner, "q=Fixture")
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(fx.catalogue.asked(), before + 1);
    // Once releases can be asked for, a member looks them up.
    fx.set_policy("manual").await;
    let found = fx
        .search(&fx.listener, "q=Fixture")
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(found["releases"].as_array().unwrap().len(), 1);
    fx.edition(&fx.listener, release(1))
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.search(&stranger, "q=Fixture")
        .await
        .assert_status(StatusCode::NOT_FOUND)
        .await;
}

#[tokio::test]
async fn a_search_is_checked_before_anything_is_sent() {
    let fx = jobs_fixture().await;
    let before = fx.catalogue.asked();
    let long = "a".repeat(201);
    for query in [
        "q=".to_owned(),
        "q=%20%09".to_owned(),
        format!("q={long}"),
        format!("q=Fixture&artist={long}"),
        "q=Fixture&limit=0".to_owned(),
        "q=Fixture&limit=26".to_owned(),
    ] {
        fx.search(&fx.owner, &query)
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
            .await;
    }
    assert_eq!(fx.catalogue.asked(), before);
}

#[tokio::test]
async fn a_catalogue_that_cannot_be_asked_says_so() {
    let fx = jobs_fixture().await;
    // The service answers that it is overloaded, every time.
    fx.catalogue.set(release(1), Reply::Status(503));
    let refused = fx
        .edition(&fx.owner, release(1))
        .await
        .assert_status(StatusCode::SERVICE_UNAVAILABLE)
        .await;
    assert_eq!(refused["code"], "musicbrainz_unavailable");
    // And an operator who turned MusicBrainz off.
    fx.state.services.use_musicbrainz(MusicBrainz::disabled());
    for refused in [
        fx.search(&fx.owner, "q=Fixture").await,
        fx.edition(&fx.owner, release(2)).await,
    ] {
        let refused = refused.assert_status(StatusCode::SERVICE_UNAVAILABLE).await;
        assert_eq!(refused["code"], "musicbrainz_unavailable");
    }
}

/// The pacer is the whole process's, and every search takes a turn an
/// enrichment pass or an approval then waits behind. One account is one
/// voice in that queue, however many requests it opens at once.
#[tokio::test]
async fn an_account_searches_one_at_a_time() {
    let fx = jobs_fixture().await;
    fx.catalogue
        .find(vec![found_json(release(1), group(1), "Fixture Album")]);
    fx.catalogue.slow(120);
    let (first, second, third) = tokio::join!(
        fx.search(&fx.owner, "q=Fixture"),
        fx.search(&fx.owner, "q=Album"),
        fx.edition(&fx.owner, release(1)),
    );
    for answer in [first, second, third] {
        answer.assert_status(StatusCode::OK).await;
    }
    assert_eq!(fx.catalogue.together(), 1);
}

/// A question put to MusicBrainz goes to its end, whatever becomes of the
/// request that asked. The pacer hands a turn out when it is asked and never
/// takes one back: dropped with its request, a question would leave its turn
/// unused, and an account opening and closing requests would push every
/// other caller, an approval included, as far away as it liked.
#[tokio::test]
async fn a_search_given_up_on_still_runs_to_its_end() {
    let fx = jobs_fixture().await;
    fx.catalogue
        .find(vec![found_json(release(1), group(1), "Fixture Album")]);
    fx.catalogue.slow(200);
    let before = (fx.catalogue.asked(), fx.catalogue.answered());
    {
        // Dropped once MusicBrainz has been asked, as a caller that hung up.
        let mut search = std::pin::pin!(fx.search(&fx.owner, "q=Fixture"));
        while fx.catalogue.asked() == before.0 {
            assert!(futures_util::poll!(search.as_mut()).is_pending());
            tokio::task::yield_now().await;
        }
    }
    // The account's next question waits for that one, and both are answered.
    fx.search(&fx.owner, "q=Album")
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(fx.catalogue.answered(), before.1 + 2);
    assert_eq!(fx.catalogue.together(), 1);
}
