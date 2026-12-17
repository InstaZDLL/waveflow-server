//! Whose turn it is in an album pass: the order of the libraries, the albums
//! that fail, what reads as an outage, and the scans that hold it back. Over
//! the fixtures of `album_fixtures`.

use super::album_fixtures::{instance, nevermind, Record, Shelf};
use super::*;

use uuid::Uuid;
use waveflow_server::services::EnrichmentPass;

/// A refusal belongs to the album and is recorded; any other failure belongs
/// to the service, marks nothing, and five in a row end the pass.
#[tokio::test]
async fn an_outage_marks_no_album_and_ends_the_pass() {
    let titles: Vec<String> = (0..8).map(|n| format!("Album {n}")).collect();
    let records: Vec<_> = titles
        .iter()
        .map(|title| Record {
            title,
            ..nevermind()
        })
        .collect();
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &records).await;
    shelf.enrol(library).await;
    shelf.catalogue.fail("Album 0", 422);
    shelf.catalogue.fail("release", 403);
    let pass = shelf.pass().await;
    assert_eq!(
        pass,
        EnrichmentPass {
            no_match: 1,
            failed: 5,
            unreachable: true,
            ..EnrichmentPass::default()
        }
    );
    assert_eq!(shelf.catalogue.asked().len(), 6);
    let decisions = shelf.decisions(library).await;
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0].title, "Album 0");
    let status = |shelf: &Shelf| {
        let services = shelf.state.services.clone();
        let owner = shelf.owner;
        async move { services.enrichment_status(owner, library).await.unwrap() }
    };
    let down = status(&shelf).await;
    assert!(down.unreachable && !down.running);
    assert_eq!((down.albums.no_match, down.albums.undecided), (1, 7));

    // Back up, the next pass takes what was left and says so.
    shelf.catalogue.failing.lock().unwrap().clear();
    let pass = shelf.pass().await;
    assert_eq!((pass.no_match, pass.failed), (7, 0));
    assert!(!status(&shelf).await.unreachable);
}

/// Five albums that always fail are asked about last, so they keep no pass
/// from the others.
#[tokio::test]
async fn albums_that_always_fail_do_not_hold_up_the_rest() {
    let titles: Vec<String> = (0..7).map(|n| format!("Album {n}")).collect();
    let records: Vec<_> = titles
        .iter()
        .map(|title| Record {
            title,
            ..nevermind()
        })
        .collect();
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &records).await;
    shelf.enrol(library).await;
    for title in &titles[..5] {
        shelf.catalogue.fail(title, 500);
    }
    let pass = shelf.pass().await;
    assert_eq!((pass.no_match, pass.failed), (0, 5));
    assert!(pass.unreachable);
    let pass = shelf.pass().await;
    assert_eq!((pass.no_match, pass.failed), (2, 5));
    // Five in a row again, after two answers and from the same five.
    assert!(!pass.unreachable);
    let left = shelf.decisions(library).await;
    assert_eq!(left.len(), 2, "{left:?}");
}

/// Nor from another library: one album failing in each of five, the sixth has
/// its turn all the same.
#[tokio::test]
async fn libraries_whose_albums_always_fail_do_not_hold_up_another() {
    let shelf = instance(true, false).await;
    for n in 0..5 {
        let title = format!("Broken {n}");
        let record = Record {
            title: &title,
            ..nevermind()
        };
        let library = shelf.library(&title, &[record]).await;
        shelf.enrol(library).await;
        shelf.catalogue.fail(&title, 500);
    }
    let healthy = shelf.library("healthy", &[nevermind()]).await;
    shelf.enrol(healthy).await;
    let down = shelf.pass().await;
    assert_eq!((down.failed, down.unreachable), (5, true));
    assert!(shelf.decisions(healthy).await.is_empty());
    assert_eq!(shelf.pass().await.no_match, 1);
    assert_eq!(shelf.decisions(healthy).await.len(), 1);
}

/// One album that always fails says nothing of the service, which answers for
/// the others.
#[tokio::test]
async fn one_failing_album_is_not_an_outage() {
    let shelf = instance(true, false).await;
    let broken = Record {
        title: "Broken",
        ..nevermind()
    };
    let library = shelf.library("shelf", &[broken, nevermind()]).await;
    shelf.enrol(library).await;
    shelf.catalogue.fail("Broken", 500);
    let pass = shelf.pass().await;
    assert_eq!((pass.failed, pass.no_match), (1, 1));
    assert!(!pass.unreachable);
    // Nor is it one when it is all that is left to ask about.
    let pass = shelf.pass().await;
    assert_eq!((pass.failed, pass.no_match), (1, 0));
    assert!(!pass.unreachable);
}

/// Among those that failed, the one that has waited longest goes first: five
/// that always fail do not keep a sixth from being tried again.
#[tokio::test]
async fn an_album_that_failed_once_is_tried_again_among_those_that_always_do() {
    let titles: Vec<String> = (0..6).map(|n| format!("Album {n}")).collect();
    let records: Vec<_> = titles
        .iter()
        .map(|title| Record {
            title,
            ..nevermind()
        })
        .collect();
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &records).await;
    shelf.enrol(library).await;
    shelf.catalogue.fail("Album", 500);
    assert_eq!(shelf.pass().await.failed, 5);
    assert_eq!(shelf.pass().await.failed, 5);
    // The last one only, from here on, is answered.
    shelf.catalogue.failing.lock().unwrap().clear();
    for title in &titles[..5] {
        shelf.catalogue.fail(title, 500);
    }
    shelf.catalogue.asked();
    assert_eq!(shelf.pass().await.no_match, 1);
    assert_eq!(shelf.decision(library, "Album 5").await.title, "Album 5");
    // Album 4 failed in the first pass only, and the other four in both.
    let asked = shelf.catalogue.asked();
    assert!(
        asked[0].contains("Album 4") && asked[1].contains("Album 5"),
        "{asked:?}"
    );
}

/// A pass asked for while one runs takes in what failed before it was asked:
/// the caller was told their request was accepted.
#[tokio::test]
async fn a_request_made_during_a_pass_retries_what_had_failed() {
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
    shelf.catalogue.fail("Nevermind", 500);
    shelf.catalogue.close();
    let services = shelf.state.services.clone();
    let running = tokio::spawn(async move { services.enrich_due_albums().await.unwrap() });
    shelf.catalogue.wait_until_asked().await;
    shelf.catalogue.asked();
    // Its failure is let through, and the next album is being asked about.
    shelf.catalogue.gate.add_permits(1);
    shelf.catalogue.wait_until_asked().await;
    shelf.catalogue.failing.lock().unwrap().clear();
    shelf
        .state
        .services
        .request_enrichment_pass(shelf.owner, library)
        .await
        .unwrap();
    shelf.catalogue.open();
    let pass = running.await.unwrap();
    assert_eq!((pass.failed, pass.no_match), (1, 2));
    assert!(!pass.unreachable);
}

/// Libraries take turns, whatever their sizes.
#[tokio::test]
async fn a_small_library_does_not_wait_for_a_large_one() {
    let shelf = instance(true, false).await;
    let large: Vec<String> = (0..4).map(|n| format!("Large {n}")).collect();
    let records: Vec<_> = large
        .iter()
        .map(|title| Record {
            title,
            ..nevermind()
        })
        .collect();
    let first = shelf.library("large", &records).await;
    let second = shelf
        .library(
            "small",
            &[Record {
                title: "Small",
                ..nevermind()
            }],
        )
        .await;
    shelf.enrol(first).await;
    shelf.enrol(second).await;
    shelf.pass().await;
    let mut order = Vec::new();
    for query in shelf.catalogue.asked() {
        let side = if query.contains("Small") {
            "small"
        } else {
            "large"
        };
        order.push(side);
    }
    order.dedup();
    assert_eq!(order, ["large", "small", "large"]);
}

/// A pass planned again goes on from the library after the last one served,
/// even when that one has nothing left.
#[tokio::test]
async fn a_pass_planned_again_goes_on_from_the_next_library() {
    let shelf = instance(true, false).await;
    let mut libraries = Vec::new();
    for (name, titles) in [
        ("first", &["First one", "First two"][..]),
        ("second", &["Second"]),
        ("third", &["Third"]),
    ] {
        let records: Vec<_> = titles
            .iter()
            .map(|title| Record {
                title,
                ..nevermind()
            })
            .collect();
        libraries.push(shelf.library(name, &records).await);
    }
    // The third is not in the plan the pass starts on.
    shelf.enrol(libraries[0]).await;
    shelf.enrol(libraries[1]).await;
    shelf.catalogue.close();
    let services = shelf.state.services.clone();
    let running = tokio::spawn(async move { services.enrich_due_albums().await.unwrap() });
    // Two questions for the first album, then the second library's is held.
    shelf.catalogue.gate.add_permits(2);
    let mut asked = Vec::new();
    for _ in 0..500 {
        asked.extend(shelf.catalogue.asked());
        if asked.iter().any(|query| query.contains("Second")) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(asked.iter().any(|query| query.contains("Second")));
    shelf.enrol(libraries[2]).await;
    shelf.catalogue.open();
    assert_eq!(running.await.unwrap().no_match, 4);
    asked.extend(shelf.catalogue.asked());
    let mut order: Vec<_> = ["First one", "First two", "Second", "Third"]
        .into_iter()
        .map(|title| (asked.iter().position(|query| query.contains(title)), title))
        .collect();
    order.sort();
    let order: Vec<_> = order.into_iter().map(|(_, title)| title).collect();
    assert_eq!(order, ["First one", "Second", "Third", "First two"]);
}

/// Nor does a pass cut short by an outage start the next one over with the same
/// library.
#[tokio::test]
async fn a_pass_goes_on_from_where_the_one_before_was_cut() {
    let shelf = instance(true, false).await;
    let titles: Vec<String> = (0..6).map(|n| format!("First {n}")).collect();
    let records: Vec<_> = titles
        .iter()
        .map(|title| Record {
            title,
            ..nevermind()
        })
        .collect();
    let first = shelf.library("first", &records).await;
    let second = shelf.library("second", &[nevermind()]).await;
    shelf.enrol(first).await;
    shelf.catalogue.fail("First", 500);
    assert_eq!(shelf.pass().await.failed, 5);
    shelf.catalogue.failing.lock().unwrap().clear();
    shelf.catalogue.asked();
    shelf.enrol(second).await;
    assert_eq!(shelf.pass().await.no_match, 7);
    let asked = shelf.catalogue.asked();
    assert!(asked[0].contains("Nevermind"), "{asked:?}");
}

/// MusicBrainz answered, so it is not down, whatever the database did with it.
#[tokio::test]
async fn an_answer_the_database_refuses_is_still_an_answer() {
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    shelf.catalogue.fail("Nevermind", 500);
    assert!(shelf.pass().await.unreachable);
    shelf.catalogue.failing.lock().unwrap().clear();
    sqlx::query(
        "CREATE TRIGGER refused BEFORE INSERT ON musicbrainz_album_decision \
         BEGIN SELECT RAISE(ABORT, 'refused'); END",
    )
    .execute(shelf.state.db.pool())
    .await
    .unwrap();
    let pass = shelf.pass().await;
    assert_eq!((pass.failed, pass.no_match), (1, 0));
    assert!(!pass.unreachable);
    assert!(shelf.decisions(library).await.is_empty());
    // The database failed the album, so MusicBrainz failing it now is news.
    shelf.catalogue.fail("Nevermind", 500);
    assert!(shelf.pass().await.unreachable);
}

/// No album is started while a scan runs, of any library.
#[tokio::test]
async fn a_running_scan_holds_the_pass_back() {
    let shelf = instance(true, false).await;
    let library = shelf.library("shelf", &[nevermind()]).await;
    shelf.enrol(library).await;
    let scan = shelf.state.scanner.begin_scan(Uuid::new_v4());
    let services = shelf.state.services.clone();
    let running = tokio::spawn(async move { services.enrich_due_albums().await.unwrap() });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(shelf.catalogue.asked().is_empty());
    assert!(!running.is_finished());
    // Held back, it compares nothing, and the status does not say it does.
    let status = shelf
        .state
        .services
        .enrichment_status(shelf.owner, library)
        .await
        .unwrap();
    assert!(!status.running);
    drop(scan);
    assert_eq!(running.await.unwrap().no_match, 1);
}

/// The same for a scan that starts in the middle of a pass: the album in hand
/// is finished, the next waits, and the status says nothing is being compared.
#[tokio::test]
async fn a_scan_that_starts_during_a_pass_holds_the_next_album_back() {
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
    let status = || {
        let services = shelf.state.services.clone();
        let owner = shelf.owner;
        async move { services.enrichment_status(owner, library).await.unwrap() }
    };
    assert!(status().await.running);
    let scan = shelf.state.scanner.begin_scan(Uuid::new_v4());
    shelf.catalogue.open();
    let mut held = status().await;
    for _ in 0..500 {
        if !held.running {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
        held = status().await;
    }
    assert!(!held.running);
    // It is not over: it goes on once the scan is.
    assert!(held.queued);
    assert_eq!((held.albums.no_match, held.albums.undecided), (1, 1));
    let asked = shelf.catalogue.asked();
    assert!(
        asked.iter().all(|query| query.contains("Nevermind")),
        "{asked:?}"
    );
    drop(scan);
    assert_eq!(running.await.unwrap().no_match, 2);
    assert!(!status().await.queued);
}

/// The background task: enrolling a library starts a pass, and a library
/// enrolled while one runs is taken by it, in its turn.
#[tokio::test]
async fn enrolling_starts_a_pass_and_joins_the_one_running() {
    let shelf = instance(true, false).await;
    let titles: Vec<String> = (0..3).map(|n| format!("Large {n}")).collect();
    let records: Vec<_> = titles
        .iter()
        .map(|title| Record {
            title,
            ..nevermind()
        })
        .collect();
    let large = shelf.library("large", &records).await;
    let late = shelf
        .library(
            "late",
            &[Record {
                title: "Late",
                ..nevermind()
            }],
        )
        .await;
    shelf
        .state
        .services
        .spawn_album_enrichment(std::future::pending());
    shelf.catalogue.close();
    shelf.enrol(large).await;
    shelf.catalogue.wait_until_asked().await;
    shelf.enrol(late).await;
    shelf.catalogue.open();
    let mut seen = Vec::new();
    for _ in 0..500 {
        seen.extend(shelf.catalogue.asked());
        if seen.iter().any(|query| query.contains("Large 2")) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let at = |title: &str| {
        seen.iter()
            .position(|query| query.contains(title))
            .unwrap_or_else(|| panic!("{title} was not asked about: {seen:?}"))
    };
    assert!(at("Large 0") < at("Late"));
    assert!(at("Late") < at("Large 1"), "{seen:?}");
}
