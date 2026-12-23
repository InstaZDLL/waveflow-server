//! The album pass of RFC-032's preview: what it asks of MusicBrainz, when,
//! and what it records. Over the fixtures of `album_fixtures`.

use super::album_fixtures::{instance, mbid, nevermind, release, Record, LENGTH};
use super::*;

use std::collections::HashSet;

use waveflow_core::enrichment::{matching::Verdict, resolve, LocalAlbum, LocalTrack};
use waveflow_core::metadata::album_match::TrackSignals;
use waveflow_server::auth::authentication::now_ms;
use waveflow_server::services::{AlbumDecisionState, EnrichmentPass};

/// The preview records a verdict per album, the core's own, and writes
/// nothing a member sees. A second pass has nothing left to ask.
#[tokio::test]
async fn a_pass_records_the_cores_verdict_and_fills_nothing() {
    let shelf = instance(true, false).await;
    let confident = release(1, "Nevermind", "Nirvana", &["In Bloom", "Lithium", "Polly"]);
    // Two of its three tracks are other songs: worth a look, no more.
    let doubtful = release(2, "Bleach", "Nirvana", &["Blew", "Floyd", "School"]);
    // The files name it, and neither its title nor its artist is theirs.
    let named = release(3, "MTV Unplugged", "Various", &["Plateau", "Lake of Fire"]);
    for release in [&confident, &doubtful, &named] {
        shelf.catalogue.knows(release.clone());
    }
    let records = [
        nevermind(),
        Record {
            title: "Bleach",
            artist: "Nirvana",
            tagged: None,
            titles: &["Blew", "Floid the Barber", "Schools Out"],
        },
        Record {
            title: "Home recording",
            artist: "Nirvana",
            tagged: Some(mbid(3)),
            titles: &["Plateau", "Lake of Fire"],
        },
        Record {
            title: "Never released",
            artist: "Nobody",
            tagged: None,
            titles: &["Silence"],
        },
    ];
    let library = shelf.library("shelf", &records).await;
    shelf.enrol(library).await;
    let pass = shelf.pass().await;
    assert_eq!(
        pass,
        EnrichmentPass {
            confident: 2,
            pending: 1,
            no_match: 1,
            // Their two artists, which this MusicBrainz has no record of.
            artists_unmatched: 2,
            ..EnrichmentPass::default()
        }
    );

    for (record, release) in records.iter().zip([&confident, &doubtful, &named]) {
        // The same album written by hand for the core, against the same
        // release: the server cannot disagree with the desktop.
        let local = LocalAlbum {
            album_id: 7,
            title: record.title.into(),
            artist: Some(record.artist.into()),
            tracks: (1..)
                .zip(record.titles)
                .map(|(number, title)| LocalTrack {
                    track_id: number,
                    signals: TrackSignals {
                        title: (*title).into(),
                        duration_ms: Some(LENGTH),
                        track_number: Some(number),
                        disc_number: Some(1),
                    },
                    file_path: String::new(),
                })
                .collect(),
        };
        let core = resolve::resolution(
            &local,
            &serde_json::from_value(release.clone()).unwrap(),
            record.tagged.is_some(),
        );
        let album = shelf.decision(library, record.title).await;
        let expected = match core.verdict {
            Verdict::Confident => AlbumDecisionState::Confident,
            Verdict::Doubtful => AlbumDecisionState::Pending,
            Verdict::NoMatch => AlbumDecisionState::NoMatch,
        };
        assert_eq!(album.state, expected, "{}", record.title);
        assert_eq!(album.score, Some(core.score.total), "{}", record.title);
        assert_eq!(album.paired_tracks, core.tracks.len() as i64);
        assert_eq!(album.named_by_files, record.tagged.is_some());
        assert_eq!(album.pending_reason, None);
    }
    let album = shelf.decision(library, "Nevermind").await;
    let found = album.release.expect("a confident album has its release");
    assert_eq!(found.id, mbid(1));
    assert_eq!(found.release_group_id, Some(mbid(801)));
    assert_eq!(found.artist.as_deref(), Some("Nirvana"));
    assert_eq!(found.track_count, Some(3));
    assert_eq!(found.date.as_deref(), Some("2011-09-27"));
    assert_eq!(found.original_release_date.as_deref(), Some("1991-09-24"));
    assert_eq!(found.genres, ["Grunge", "Alternative Rock"]);
    let nothing = shelf.decision(library, "Never released").await;
    assert_eq!(nothing.state, AlbumDecisionState::NoMatch);
    assert!(nothing.release.is_none() && nothing.score.is_none());

    // The recording of each track is the one of its title.
    let recording: String =
        sqlx::query_scalar("SELECT recording_id FROM musicbrainz_track_match WHERE track_id = ?")
            .bind(shelf.track("Lithium").await.to_string())
            .fetch_one(shelf.state.db.pool())
            .await
            .unwrap();
    assert_eq!(recording, mbid(1501));

    // The release the files name is looked up, never searched for.
    let asked = shelf.catalogue.asked();
    assert!(asked.contains(&format!("/release/{}", mbid(3))));
    assert!(
        asked.iter().all(|query| !query.contains("Home recording")),
        "{asked:?}"
    );

    for untouched in [
        "SELECT COUNT(*) FROM album WHERE year IS NOT NULL OR original_release_date IS NOT NULL \
           OR artwork_hash IS NOT NULL",
        "SELECT COUNT(*) FROM track WHERE year IS NOT NULL OR genre_display IS NOT NULL",
        "SELECT COUNT(*) FROM track_genre",
        "SELECT COUNT(*) FROM musicbrainz_album_fill",
        "SELECT COUNT(*) FROM musicbrainz_track_fill",
    ] {
        let count: i64 = sqlx::query_scalar(untouched)
            .fetch_one(shelf.state.db.pool())
            .await
            .unwrap();
        assert_eq!(count, 0, "{untouched}");
    }

    assert_eq!(shelf.pass().await, EnrichmentPass::default());
    assert!(shelf.catalogue.asked().is_empty());
}

/// Both switches are needed, and the client being there is neither: external
/// workers build it too.
#[tokio::test]
async fn nothing_is_asked_unless_the_operator_and_the_library_say_so() {
    let workers = instance(false, true).await;
    let library = workers.library("shelf", &[nevermind()]).await;
    // Enrolled while the operator allowed it, which they no longer do.
    sqlx::query("UPDATE library SET enrich = 1 WHERE id = ?")
        .bind(library.to_string())
        .execute(workers.state.db.pool())
        .await
        .unwrap();
    assert!(workers.state.services.musicbrainz().is_enabled());
    assert_eq!(workers.pass().await, EnrichmentPass::default());
    assert!(workers.catalogue.asked().is_empty());

    let shelf = instance(true, false).await;
    let left_out = shelf.library("left-out", &[nevermind()]).await;
    assert_eq!(shelf.pass().await, EnrichmentPass::default());
    assert!(shelf.catalogue.asked().is_empty());
    shelf.enrol(left_out).await;
    assert_eq!(shelf.pass().await.no_match, 1);
    assert!(!shelf.catalogue.asked().is_empty());
}

/// A result is bound to the album it compared: one corrected while
/// MusicBrainz was being asked is thrown away, and the album is taken again
/// as it now is.
#[tokio::test]
async fn an_album_that_changes_while_it_is_asked_about_is_taken_again() {
    let shelf = instance(true, false).await;
    shelf.catalogue.knows(release(
        1,
        "Nevermind",
        "Nirvana",
        &["In Bloom", "Lithium", "Polly"],
    ));
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    shelf.catalogue.close();
    let services = shelf.state.services.clone();
    let running = tokio::spawn(async move { services.enrich_due_albums().await.unwrap() });
    shelf.catalogue.wait_until_asked().await;
    let polly = shelf.track("Polly").await;
    shelf.retitle(polly, "Something else entirely").await;
    shelf.catalogue.open();
    let pass = running.await.unwrap();
    assert_eq!((pass.dropped, pass.confident, pass.pending), (1, 0, 1));
    // The correction is what was compared.
    let album = shelf.decision(library, "Nevermind").await;
    assert_eq!(album.state, AlbumDecisionState::Pending);
}

/// A library taken out while one of its albums is being asked about: the
/// answer in flight is not recorded, and its other albums are not asked about.
#[tokio::test]
async fn leaving_drops_the_answer_in_flight_and_asks_nothing_more() {
    let shelf = instance(true, false).await;
    let library = shelf
        .library(
            "shelf",
            &[
                nevermind(),
                Record {
                    title: "Bleach",
                    ..nevermind()
                },
            ],
        )
        .await;
    shelf.enrol(library).await;
    shelf.catalogue.close();
    let services = shelf.state.services.clone();
    let running = tokio::spawn(async move { services.enrich_due_albums().await.unwrap() });
    shelf.catalogue.wait_until_asked().await;
    shelf
        .state
        .services
        .set_library_enrichment(shelf.owner, library, false)
        .await
        .unwrap();
    shelf.catalogue.open();
    let pass = running.await.unwrap();
    assert_eq!(pass.dropped, 1);
    assert_eq!(pass.confident + pass.pending + pass.no_match, 0);
    assert!(shelf.decisions(library).await.is_empty());
    let asked = shelf.catalogue.asked();
    assert!(
        asked.iter().all(|query| query.contains("Nevermind")),
        "{asked:?}"
    );
}

/// Enrolled again before the answer came back, the library is asked about
/// afresh: what was asked under the consent that was withdrawn is not kept.
#[tokio::test]
async fn coming_back_does_not_keep_what_was_asked_before_leaving() {
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    shelf.catalogue.close();
    let services = shelf.state.services.clone();
    let running = tokio::spawn(async move { services.enrich_due_albums().await.unwrap() });
    shelf.catalogue.wait_until_asked().await;
    for enabled in [false, true] {
        shelf
            .state
            .services
            .set_library_enrichment(shelf.owner, library, enabled)
            .await
            .unwrap();
    }
    shelf.catalogue.open();
    let pass = running.await.unwrap();
    assert_eq!((pass.dropped, pass.no_match), (1, 1));
}

/// A library taken out leaves, whether the caller waited for the answer or not.
#[tokio::test]
async fn a_caller_that_hangs_up_still_takes_its_library_out() {
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    let services = &shelf.state.services;
    // The database is busy, so the caller gives up before anything is written.
    let busy = shelf
        .state
        .db
        .pool()
        .begin_with("BEGIN IMMEDIATE")
        .await
        .unwrap();
    let leaving = services.set_library_enrichment(shelf.owner, library, false);
    assert!(tokio::time::timeout(Duration::from_millis(100), leaving)
        .await
        .is_err());
    busy.rollback().await.unwrap();
    for _ in 0..500 {
        let status = services
            .enrichment_status(shelf.owner, library)
            .await
            .unwrap();
        if !status.enabled {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the library is still enrolled");
}

/// Only that library's answer: another one leaving costs this one nothing.
#[tokio::test]
async fn a_library_that_leaves_drops_no_answer_of_another() {
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &[nevermind()]).await;
    let other = shelf.library("other", &[]).await;
    shelf.enrol(library).await;
    shelf.enrol(other).await;
    shelf.catalogue.close();
    let services = shelf.state.services.clone();
    let running = tokio::spawn(async move { services.enrich_due_albums().await.unwrap() });
    shelf.catalogue.wait_until_asked().await;
    shelf
        .state
        .services
        .set_library_enrichment(shelf.owner, other, false)
        .await
        .unwrap();
    shelf.catalogue.open();
    let pass = running.await.unwrap();
    assert_eq!((pass.dropped, pass.no_match), (0, 1));
}

/// Once the server is shutting down nothing more is sent, and the album in
/// hand is left for the next start.
#[tokio::test]
async fn a_server_shutting_down_asks_nothing_more() {
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    shelf.catalogue.close();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let stopping = waveflow_server::Stopping::on(async move {
        let _ = stopped.await;
    });
    shelf
        .state
        .services
        .spawn_album_enrichment(stopping.asked());
    shelf.catalogue.wait_until_asked().await;
    shelf.catalogue.asked();
    stop.send(()).unwrap();
    let mut running = true;
    for _ in 0..500 {
        let status = shelf
            .state
            .services
            .enrichment_status(shelf.owner, library)
            .await
            .unwrap();
        running = status.running;
        if !running {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(!running, "the pass is still said to be running");
    shelf.catalogue.open();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(shelf.catalogue.asked().is_empty());
    assert!(shelf.decisions(library).await.is_empty());
}

/// An album that was confident and gained a track is held to its own release,
/// in one request: still confident when the track is on it, for someone to
/// look at when it is not.
#[tokio::test]
async fn a_confident_album_that_changes_is_held_to_its_own_release() {
    let shelf = instance(true, false).await;
    shelf.catalogue.knows(release(
        1,
        "Nevermind",
        "Nirvana",
        &["In Bloom", "Lithium", "Polly", "Breed"],
    ));
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    assert_eq!(shelf.pass().await.confident, 1);
    shelf.catalogue.asked();

    let album = shelf.decision(library, "Nevermind").await;
    assert!(!album.outdated);
    shelf.add(library, &nevermind(), "Breed", 4).await;
    // Until it is compared again, what is shown is not about this album.
    let album = shelf.decision(library, "Nevermind").await;
    assert_eq!(album.state, AlbumDecisionState::Confident);
    assert!(album.outdated);
    assert_eq!(shelf.pass().await.confident, 1);
    assert!(!shelf.decision(library, "Nevermind").await.outdated);
    let own = format!("/release/{}", mbid(1));
    assert_eq!(shelf.catalogue.asked(), [own.as_str()]);
    let album = shelf.decision(library, "Nevermind").await;
    assert_eq!((album.track_count, album.paired_tracks), (4, 4));

    shelf
        .add(library, &nevermind(), "An interview from 1993", 5)
        .await;
    assert_eq!(shelf.pass().await.pending, 1);
    assert_eq!(shelf.catalogue.asked(), [own.as_str()]);
    let album = shelf.decision(library, "Nevermind").await;
    assert_eq!(album.state, AlbumDecisionState::Pending);
    assert_eq!(album.pending_reason.as_deref(), Some("no_longer_confident"));
    assert_eq!((album.track_count, album.paired_tracks), (5, 4));
    assert_eq!(album.release.unwrap().id, mbid(1));

    // What the matcher does not read moves nothing.
    sqlx::query("UPDATE track SET year = 1993, bpm = 120, comment = 'x'")
        .execute(shelf.state.db.pool())
        .await
        .unwrap();
    assert_eq!(shelf.pass().await, EnrichmentPass::default());
    assert!(shelf.catalogue.asked().is_empty());
}

/// A release gone from MusicBrainz is no release to hold an album to: it is
/// searched for again.
#[tokio::test]
async fn a_confident_album_whose_release_is_gone_is_searched_for_again() {
    let shelf = instance(true, false).await;
    let titles = ["In Bloom", "Lithium", "Polly"];
    shelf
        .catalogue
        .knows(release(1, "Nevermind", "Nirvana", &titles));
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    assert_eq!(shelf.pass().await.confident, 1);
    shelf.catalogue.forget();
    shelf
        .catalogue
        .knows(release(2, "Nevermind", "Nirvana", &titles));
    let polly = shelf.track("Polly").await;
    shelf.retitle(polly, "Polly!").await;
    assert_eq!(shelf.pass().await.confident, 1);
    let album = shelf.decision(library, "Nevermind").await;
    assert_eq!(album.release.unwrap().id, mbid(2));
    assert_eq!(album.pending_reason, None);
    shelf.catalogue.asked();

    // Named by the files, the one that is gone is still asked for once only.
    let tagged = Record {
        title: "Incesticide",
        tagged: Some(mbid(3)),
        titles: &["Dive", "Sliver"],
        ..nevermind()
    };
    let titles = ["Dive", "Sliver"];
    shelf
        .catalogue
        .knows(release(3, "Incesticide", "Nirvana", &titles));
    let other = shelf.library("other", &[tagged]).await;
    shelf.enrol(other).await;
    assert_eq!(shelf.pass().await.confident, 1);
    shelf.catalogue.forget();
    shelf
        .catalogue
        .knows(release(4, "Incesticide", "Nirvana", &titles));
    shelf.catalogue.asked();
    let sliver = shelf.track("Sliver").await;
    shelf.retitle(sliver, "Sliver!").await;
    assert_eq!(shelf.pass().await.confident, 1);
    let gone = format!("/release/{}", mbid(3));
    let asked = shelf.catalogue.asked();
    assert_eq!(asked.iter().filter(|path| **path == gone).count(), 1);
    assert_eq!(asked.len(), 3, "{asked:?}");
}

/// A `no_match` is asked about again once it is thirty days old, and not
/// before.
#[tokio::test]
async fn what_matched_nothing_is_asked_again_after_thirty_days() {
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    assert_eq!(shelf.pass().await.no_match, 1);
    shelf.catalogue.asked();
    shelf.catalogue.knows(release(
        1,
        "Nevermind",
        "Nirvana",
        &["In Bloom", "Lithium", "Polly"],
    ));
    let day = 24 * 60 * 60 * 1000;
    let age = |days: i64| {
        sqlx::query("UPDATE musicbrainz_album_decision SET compared_at = ?")
            .bind(now_ms() - days * day)
    };
    age(29).execute(shelf.state.db.pool()).await.unwrap();
    assert_eq!(shelf.pass().await, EnrichmentPass::default());
    assert!(shelf.catalogue.asked().is_empty());
    age(30).execute(shelf.state.db.pool()).await.unwrap();
    assert_eq!(shelf.pass().await.confident, 1);
}

/// Files naming a release MusicBrainz merged into another are answered with
/// the one that remains. The album was confident all the same, and says why it
/// waits when it stops being so.
#[tokio::test]
async fn an_album_whose_files_name_a_merged_release_says_why_it_waits() {
    let shelf = instance(true, false).await;
    let mut merged = release(1, "Nevermind", "Nirvana", &["In Bloom", "Lithium", "Polly"]);
    merged["answers-to"] = serde_json::json!(mbid(9));
    shelf.catalogue.knows(merged);
    let tagged = Record {
        tagged: Some(mbid(9)),
        ..nevermind()
    };
    let library = shelf.library("shelf", &[tagged]).await;
    shelf.enrol(library).await;
    assert_eq!(shelf.pass().await.confident, 1);
    let album = shelf.decision(library, "Nevermind").await;
    assert_eq!(album.release.unwrap().id, mbid(1));
    let tagged = Record {
        tagged: Some(mbid(9)),
        ..nevermind()
    };
    shelf.add(library, &tagged, "An interview", 4).await;
    assert_eq!(shelf.pass().await.pending, 1);
    let album = shelf.decision(library, "Nevermind").await;
    assert_eq!(album.pending_reason.as_deref(), Some("no_longer_confident"));
}

/// A pair whose recording is not an identifier is an answer out of shape:
/// nothing is recorded, rather than a confident album with a pair missing.
#[tokio::test]
async fn a_pair_without_an_identifier_records_nothing() {
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    let good = release(1, "Nevermind", "Nirvana", &["In Bloom", "Lithium", "Polly"]);
    let mut bad = good.clone();
    // As long as one, so that nothing further on would refuse it.
    bad["media"][0]["tracks"][1]["recording"]["id"] = "z".repeat(36).into();
    let mut missing = good.clone();
    missing["media"][0]["tracks"][1]
        .as_object_mut()
        .unwrap()
        .remove("recording");
    for answer in [bad, missing] {
        shelf.catalogue.forget();
        shelf.catalogue.knows(answer);
        let pass = shelf.pass().await;
        assert_eq!((pass.failed, pass.confident), (1, 0));
        assert!(shelf.decisions(library).await.is_empty());
    }
    shelf.catalogue.forget();
    shelf.catalogue.knows(good);
    assert_eq!(shelf.pass().await.confident, 1);
}

/// The pairs of an album follow its tracks: a track that moved to another
/// album is that album's once it is compared, and the one it left forgets it.
#[tokio::test]
async fn a_track_that_moves_takes_its_pair_with_it() {
    let shelf = instance(true, false).await;
    shelf.catalogue.knows(release(
        1,
        "Nevermind",
        "Nirvana",
        &["In Bloom", "Lithium", "Polly"],
    ));
    shelf
        .catalogue
        .knows(release(2, "Incesticide", "Nirvana", &["Dive", "Polly"]));
    let library = shelf
        .library(
            "shelf",
            &[
                // First, so that it is compared before the album the track
                // leaves, while that one still holds the pair.
                Record {
                    title: "Incesticide",
                    titles: &["Dive"],
                    ..nevermind()
                },
                nevermind(),
            ],
        )
        .await;
    shelf.enrol(library).await;
    shelf.pass().await;
    let polly = shelf.track("Polly").await;
    sqlx::query(
        "UPDATE track SET album_id = (SELECT id FROM album WHERE title = 'Incesticide'), \
           track_number = 2 WHERE id = ?",
    )
    .bind(polly.to_string())
    .execute(shelf.state.db.pool())
    .await
    .unwrap();
    shelf.pass().await;
    for (title, pairs) in [("Nevermind", 2), ("Incesticide", 2)] {
        let album = shelf.decision(library, title).await;
        assert_eq!(album.state, AlbumDecisionState::Confident, "{title}");
        assert_eq!(album.paired_tracks, pairs, "{title}");
    }
    let recordings: Vec<String> =
        sqlx::query_scalar("SELECT recording_id FROM musicbrainz_track_match")
            .fetch_all(shelf.state.db.pool())
            .await
            .unwrap();
    assert_eq!(recordings.len(), 4);
    assert_eq!(recordings.iter().collect::<HashSet<_>>().len(), 4);
}
