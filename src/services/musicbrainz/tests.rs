//! What moves an album's signature, and what an album is asked when it is due.

use super::album::{Album, TrackRow};
use super::credits;
use super::pass::{due, Ask, Outage, Recorded, Turn, TurnError, NO_MATCH_RETRY_MS};
use super::record::{outcome, whole_date, Decided, Known, Outcome};
use super::{AlbumDecisionState, EnrichmentRuntime};
use crate::config::MusicBrainzSettings;

const RELEASE: &str = "0f4b3b8e-8a3e-4b8c-9d7a-1a2b3c4d5e6f";
const OTHER: &str = "1b022e01-4da6-387b-8658-8678046e4cef";

fn track(id: &str, title: &str, number: i64) -> TrackRow {
    TrackRow {
        disc: 1,
        number,
        title: title.into(),
        id: id.into(),
        duration_ms: 180_000,
        track_number: Some(number),
        disc_number: Some(1),
        release: None,
    }
}

fn album(tracks: Vec<TrackRow>) -> Album {
    Album::new(
        "album".into(),
        "library".into(),
        "Nevermind".into(),
        Some("Nirvana".into()),
        Some(1991),
        tracks,
    )
}

fn tagged(releases: &[Option<&str>]) -> Option<String> {
    let tracks = releases
        .iter()
        .enumerate()
        .map(|(index, release)| TrackRow {
            release: release.map(str::to_owned),
            ..track(&format!("t{index}"), "Song", index as i64)
        })
        .collect();
    album(tracks).tagged_release
}

#[test]
fn the_signature_moves_with_everything_the_matcher_reads_and_not_with_the_order() {
    let one = track("a", "In Bloom", 1);
    let two = track("b", "Lithium", 2);
    let base = album(vec![one.clone(), two.clone()]);
    assert_eq!(base.signature.len(), 64);
    let reversed = album(vec![two.clone(), one.clone()]);
    assert_eq!(base.signature, reversed.signature);
    assert_eq!(base.track_ids, reversed.track_ids);

    let changed = [
        TrackRow {
            id: "c".into(),
            ..one.clone()
        },
        TrackRow {
            title: "In Bloom!".into(),
            ..one.clone()
        },
        TrackRow {
            duration_ms: 180_001,
            ..one.clone()
        },
        TrackRow {
            track_number: None,
            ..one.clone()
        },
        TrackRow {
            disc_number: None,
            ..one.clone()
        },
        TrackRow {
            release: Some(RELEASE.into()),
            ..one.clone()
        },
    ];
    for row in changed {
        let moved = album(vec![row.clone(), two.clone()]);
        assert_ne!(base.signature, moved.signature, "{row:?}");
    }
    assert_ne!(base.signature, album(vec![one.clone()]).signature);
    let named = |title: &str, artist: Option<&str>, year: Option<i64>| {
        Album::new(
            "album".into(),
            "library".into(),
            title.into(),
            artist.map(str::to_owned),
            year,
            vec![one.clone(), two.clone()],
        )
        .signature
    };
    let nirvana = Some("Nirvana");
    // The year is weighed apart.
    for year in [None, Some(1991), Some(1990)] {
        assert_eq!(base.signature, named("Nevermind", nirvana, year));
    }
    assert_ne!(base.signature, named("Nevermind 2", nirvana, None));
    assert_ne!(base.signature, named("Nevermind", None, None));
}

#[test]
fn files_name_a_release_only_when_they_name_one() {
    assert_eq!(tagged(&[None, None]), None);
    // Some files untagged are not a second opinion.
    assert_eq!(tagged(&[Some(RELEASE), None]).as_deref(), Some(RELEASE));
    // One identifier, whatever its case and its spaces.
    let loud = format!(" {} ", RELEASE.to_uppercase());
    assert_eq!(
        tagged(&[Some(RELEASE), Some(&loud)]).as_deref(),
        Some(RELEASE)
    );
    assert_eq!(tagged(&[Some(RELEASE), Some(OTHER)]), None);
    // A tag can hold anything; what is not an identifier names nothing.
    assert_eq!(tagged(&[Some("../artist/x")]), None);
    assert_eq!(
        tagged(&[Some("unknown"), Some(RELEASE)]).as_deref(),
        Some(RELEASE)
    );
}

#[test]
fn a_length_of_zero_is_not_a_length() {
    let silent = TrackRow {
        duration_ms: 0,
        ..track("a", "In Bloom", 1)
    };
    let read = album(vec![silent, track("b", "Lithium", 2)]);
    assert_eq!(read.local.tracks[0].signals.duration_ms, None);
    assert_eq!(read.local.tracks[1].signals.duration_ms, Some(180_000));
}

#[test]
fn an_album_is_due_when_new_moved_or_unmatched_for_thirty_days() {
    let now = 10 * NO_MATCH_RETRY_MS;
    let recorded = |state, release: Option<&str>, compared_at| Recorded {
        state,
        signature: "same".into(),
        release_id: release.map(str::to_owned),
        compared_at,
        updated_at: compared_at,
        named_by_files: false,
        first_year: Some(2000),
        dated_earlier: false,
        decided: Decided::default(),
        accept_asked_by: None,
        credits_settled: false,
    };
    assert_eq!(due("same", None, None, None, false, now), Some(Ask::Anew));

    // Settled while it reads the same, however old.
    for state in [
        AlbumDecisionState::Applied,
        AlbumDecisionState::Confident,
        AlbumDecisionState::Pending,
        AlbumDecisionState::Rejected,
    ] {
        let old = recorded(state, Some(RELEASE), 0);
        assert_eq!(
            due("same", None, None, Some(&old), false, now),
            None,
            "{state:?}"
        );
    }
    let no_match = |at| recorded(AlbumDecisionState::NoMatch, None, at);
    let fresh = no_match(now - NO_MATCH_RETRY_MS + 1);
    assert_eq!(due("same", None, None, Some(&fresh), false, now), None);
    let stale = no_match(now - NO_MATCH_RETRY_MS);
    assert_eq!(
        due("same", None, None, Some(&stale), false, now),
        Some(Ask::Anew)
    );
    assert_eq!(
        due("moved", None, None, Some(&fresh), false, now),
        Some(Ask::Anew)
    );

    // A confident album that moved is held to its own release, unless its
    // files now name another.
    let confident = recorded(AlbumDecisionState::Confident, Some(RELEASE), now);
    let own = Some(Ask::StillFits(RELEASE.into()));
    assert_eq!(due("moved", None, None, Some(&confident), false, now), own);
    assert_eq!(
        due("moved", Some(RELEASE), None, Some(&confident), false, now),
        own
    );
    assert_eq!(
        due("moved", Some(OTHER), None, Some(&confident), false, now),
        Some(Ask::Anew)
    );
    let pending = recorded(AlbumDecisionState::Pending, Some(RELEASE), now);
    assert_eq!(
        due("moved", None, None, Some(&pending), false, now),
        Some(Ask::Anew)
    );
    // An applied one too, so that what it filled reaches its new tracks.
    let applied = recorded(AlbumDecisionState::Applied, Some(RELEASE), now);
    assert_eq!(due("moved", None, None, Some(&applied), false, now), own);

    // A refused one is left alone, whatever happens to it and to the setting.
    let refused = recorded(AlbumDecisionState::Rejected, Some(RELEASE), now);
    for (signature, tagged) in [("same", None), ("moved", None), ("moved", Some(OTHER))] {
        assert_eq!(
            due(signature, tagged, None, Some(&refused), true, now),
            None
        );
    }

    // A confident one is due as it stands when it is to be applied: by the
    // operator's setting, or because a manager accepted it. Nothing else is.
    assert_eq!(due("same", None, None, Some(&confident), true, now), own);
    let accepted = Recorded {
        accept_asked_by: Some("manager".into()),
        credits_settled: false,
        ..confident.clone()
    };
    assert_eq!(due("same", None, None, Some(&accepted), false, now), own);
    for settled in [&pending, &applied, &fresh] {
        assert_eq!(due("same", None, None, Some(settled), true, now), None);
    }
}

/// The files' year is held against a release nobody has decided on, when it
/// comes to contradict it and when it no longer does. What someone accepted or
/// refused does not move with it.
#[test]
fn a_year_that_changes_reopens_only_what_it_was_weighed_in() {
    let now = 0;
    let recorded = |state, dated_earlier, named_by_files| Recorded {
        state,
        signature: "same".into(),
        release_id: Some(RELEASE.into()),
        compared_at: 0,
        updated_at: 0,
        named_by_files,
        first_year: Some(2000),
        dated_earlier,
        decided: Decided::default(),
        accept_asked_by: None,
        credits_settled: false,
    };
    let asked = |album: &Recorded, year| due("same", None, year, Some(album), false, now).is_some();
    let confident = recorded(AlbumDecisionState::Confident, false, false);
    assert!(asked(&confident, Some(1999)));
    for fits in [None, Some(2000), Some(2011)] {
        assert!(!asked(&confident, fits));
    }
    let doubted = recorded(AlbumDecisionState::Pending, true, false);
    assert!(!asked(&doubted, Some(1999)));
    assert!(asked(&doubted, Some(2000)) && asked(&doubted, None));
    let named = recorded(AlbumDecisionState::Confident, false, true);
    assert!(!asked(&named, Some(1999)));
    for settled in [
        AlbumDecisionState::Applied,
        AlbumDecisionState::Pending,
        AlbumDecisionState::Rejected,
    ] {
        let album = recorded(settled, false, false);
        assert!(!asked(&album, Some(1999)) && !asked(&album, Some(2011)));
    }
}

#[test]
fn what_is_recorded_depends_on_what_was_decided_before() {
    use AlbumDecisionState::{Applied, Confident, NoMatch, Pending};
    let lost = Some("no_longer_confident");
    let dated = Some("dated_earlier");
    let known = |before| Known {
        before,
        ..Known::default()
    };
    let own = |before| Known {
        own: true,
        ..known(Some(before))
    };
    // Nothing decided before: the core's word, unless the files are older than
    // the record, and applied only where that was asked for.
    for state in [Confident, Pending, NoMatch] {
        assert_eq!(outcome(state, known(None)), Outcome::Record(state, None));
    }
    let apply = Known {
        apply: true,
        ..known(None)
    };
    assert_eq!(outcome(Confident, apply), Outcome::Record(Applied, None));
    assert_eq!(outcome(Pending, apply), Outcome::Record(Pending, None));
    let earlier = Known {
        earlier: true,
        ..apply
    };
    assert_eq!(outcome(Confident, earlier), Outcome::Record(Pending, dated));

    // An applied album stays so with its own release, over an old doubt too,
    // and waits for someone with another.
    let extended = Known {
        earlier: true,
        ..own(Applied)
    };
    assert_eq!(outcome(Confident, extended), Outcome::Record(Applied, None));
    assert_eq!(
        outcome(Confident, known(Some(Applied))),
        Outcome::Record(Confident, None)
    );
    for before in [Applied, Confident] {
        assert_eq!(
            outcome(Pending, own(before)),
            Outcome::Record(Pending, lost)
        );
    }
    assert_eq!(
        outcome(Pending, own(Pending)),
        Outcome::Record(Pending, None)
    );

    // Nothing found does not orphan what was filled.
    let filled = Known {
        filled: true,
        ..known(Some(Pending))
    };
    assert_eq!(outcome(NoMatch, filled), Outcome::Keep(Pending, lost));
    assert_eq!(
        outcome(NoMatch, known(Some(Applied))),
        Outcome::Keep(Pending, lost)
    );
    assert_eq!(
        outcome(NoMatch, known(Some(Confident))),
        Outcome::Record(NoMatch, None)
    );
}

#[test]
fn only_a_whole_date_is_filled() {
    for date in ["1991", "1991-09", "1991-09-24"] {
        assert_eq!(whole_date(date), Some(date));
    }
    for date in [
        "",
        "91",
        "????-09-24",
        "1991-",
        "1991-9",
        "1991-09-24-01",
        "1991/09",
        "0001",
        "\u{661}\u{669}\u{669}\u{661}",
    ] {
        assert_eq!(whole_date(date), None, "{date:?}");
    }
}

#[test]
fn only_albums_that_had_not_failed_before_tell_of_an_outage() {
    // Nothing answered, from the first failure on.
    let mut first = Outage::since(false);
    first.failed(false);
    assert!(first.is_down());
    first.answered();
    assert!(!first.is_down());
    // Once something was, five in a row.
    for _ in 0..4 {
        first.failed(false);
    }
    assert!(!first.is_down());
    first.failed(false);
    assert!(first.is_down());

    // Four that always fail do not turn one new failure into five.
    let mut mixed = Outage::since(false);
    mixed.answered();
    mixed.failed(false);
    for _ in 0..4 {
        mixed.failed(true);
    }
    assert!(!mixed.is_down());

    // The ones that always fail leave the last word standing, either way.
    for before in [false, true] {
        let mut known = Outage::since(before);
        for _ in 0..10 {
            known.failed(true);
        }
        assert_eq!(known.is_down(), before);
        known.answered();
        assert!(!known.is_down());
    }
}

#[test]
fn a_failure_is_forgotten_with_its_turn_or_its_album() {
    let runtime = EnrichmentRuntime::new(&MusicBrainzSettings::off());
    // One lock at a time: two in one expression would wait on each other.
    let order = |album: &str| runtime.failed().get(album).map(|failure| failure.order);
    for album in ["first", "second", "gone"] {
        runtime.note_failure(album, Some(true));
    }
    assert!(order("first") < order("second"));
    // Failing again, it has waited less than the others.
    runtime.note_failure("first", Some(true));
    assert!(order("first") > order("second"));
    runtime.forget_failure("second");
    runtime.keep_failures(&["first"].into());
    assert!(order("first").is_some());
    assert_eq!((order("second"), order("gone")), (None, None));
}

#[test]
fn a_request_is_queued_until_a_pass_takes_it_up() {
    let runtime = EnrichmentRuntime::new(&MusicBrainzSettings::off());
    assert!(!runtime.queued());
    runtime.ask();
    assert!(runtime.queued());
    // One that arrives while the pass reads what is due is still to take up.
    let taken = *runtime.0.asked.borrow();
    runtime.ask();
    runtime.planned(taken);
    assert!(runtime.queued());
    runtime.planned(taken + 1);
    assert!(!runtime.queued());
    // Stopped by a scan, it is to go on, until it has read what is left or
    // given up on it.
    runtime.pass().held = true;
    assert!(runtime.queued());
    runtime.planned(taken + 1);
    assert!(!runtime.queued());
}

/// What MusicBrainz failing an album says depends on what it did the last time
/// it was asked: an answer makes the next failure news, kept or not, and a turn
/// in which nothing was asked changes nothing.
#[test]
fn a_failure_is_repeated_only_when_musicbrainz_failed_the_album_last() {
    let runtime = EnrichmentRuntime::new(&MusicBrainzSettings::off());
    let failed = Some(true);
    let answered = Some(false);
    assert!(!runtime.note_failure("album", failed));
    assert!(runtime.note_failure("album", failed));
    runtime.forget_failure("album");
    assert!(!runtime.note_failure("album", None));
    assert!(!runtime.note_failure("album", failed));
    assert!(runtime.note_failure("album", None));
    assert!(runtime.note_failure("album", failed));
    assert!(runtime.note_failure("album", answered));
    assert!(!runtime.note_failure("album", failed));
}

/// A scan that begins after the plan, or while the album is being read, holds
/// the album back before anything is asked. Both are too short to land a scan
/// in from outside, so the turn is taken here with one already running.
#[tokio::test]
async fn an_album_whose_turn_comes_during_a_scan_is_held() {
    let temp = tempfile::tempdir().unwrap();
    let state = crate::initialize(&crate::config::Config::for_data_dir(
        temp.path().join("data"),
    ))
    .await
    .unwrap();
    for statement in [
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES ('00000000-0000-4000-8000-000000000001', 'owner', \
                 'this-account-never-authenticates', 'user', 0, 1, 1)",
        "INSERT INTO library (id, owner_user_id, name, root_path, visibility, created_at, \
           updated_at, enrich) \
         VALUES ('00000000-0000-4000-8000-000000000002', \
                 '00000000-0000-4000-8000-000000000001', 'shelf', '/shelf', 'private', 1, 1, 1)",
        "INSERT INTO album (id, library_id, title, canonical_title, created_at, updated_at) \
         VALUES ('album', '00000000-0000-4000-8000-000000000002', 'Nevermind', 'nevermind', 1, 1)",
        "INSERT INTO track (id, library_id, album_id, relative_path, file_size, \
           file_modified_at, quick_hash, full_hash, title, duration_ms, created_at, updated_at) \
         VALUES ('track', '00000000-0000-4000-8000-000000000002', 'album', 'a.flac', 1, 1, \
                 printf('%064d', 1), printf('%064d', 1), 'Polly', 180000, 1, 1)",
    ] {
        sqlx::query(statement)
            .execute(state.db.pool())
            .await
            .unwrap();
    }
    // Nothing listens there: an album that is asked about fails.
    let musicbrainz = crate::remote::musicbrainz::MusicBrainz::with_base(
        &MusicBrainzSettings {
            enabled: true,
            ..MusicBrainzSettings::off()
        },
        "http://127.0.0.1:1",
        std::time::Duration::ZERO,
        std::time::Duration::ZERO,
    )
    .unwrap();
    let client = musicbrainz.client().unwrap();
    let scan = state.scanner.begin_scan(uuid::Uuid::new_v4());
    let held = state.services.compare_album(client, "album", true).await;
    assert!(matches!(held, Ok(Turn::Held)), "{held:?}");
    drop(scan);
    let asked = state.services.compare_album(client, "album", true).await;
    assert!(matches!(asked, Err(TurnError::Service(_))), "{asked:?}");
}

fn said(
    role: &str,
    name: &str,
    detail: &str,
    artist: Option<&str>,
) -> waveflow_core::enrichment::Credit {
    waveflow_core::enrichment::Credit {
        role: role.into(),
        name: name.into(),
        detail: detail.into(),
        artist_mbid: artist.map(str::to_owned),
    }
}

/// MusicBrainz is typed by hand. What is kept of a track's credits is what
/// says something, once, at a length a row can be shown at, and no more than
/// a track is ever credited with.
#[test]
fn the_credits_kept_are_bounded_and_say_something() {
    let long = "é".repeat(500);
    let kept = credits::rows(&[
        said("producer", "  Butch Vig ", "", Some(RELEASE)),
        // Said twice, once it is trimmed.
        said("producer", "Butch Vig", "", None),
        // The same name in another capacity is another credit.
        said("mix", "Butch Vig", "", Some("not-an-identifier")),
        said("", "Nobody's role", "", None),
        said("vocal", "   ", "lead vocals", None),
        said("instrument", &long, &long, None),
    ]);
    let read: Vec<_> = kept
        .iter()
        .map(|row| {
            (
                row.role.as_str(),
                row.name.chars().count(),
                row.artist_mbid.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("producer", 9, Some(RELEASE)),
            ("mix", 9, None),
            ("instrument", 200, None),
        ]
    );
    assert_eq!(kept[2].detail.chars().count(), 200);

    let many: Vec<_> = (0..60)
        .map(|index| said("performer", &format!("Player {index}"), "", None))
        .collect();
    let kept = credits::rows(&many);
    assert_eq!(kept.len(), 40);
    assert_eq!(kept[39].name, "Player 39");
}

/// An applied album is owed its credits until it has been given them, and
/// only while the operator lets a match give any. Nothing else is: an album
/// that waits, or one someone refused, was given nothing to complete.
#[test]
fn only_an_applied_album_is_owed_its_credits() {
    use AlbumDecisionState::{Applied, Confident, NoMatch, Pending, Rejected};
    let recorded = |state, settled| Recorded {
        state,
        signature: "same".into(),
        release_id: Some(RELEASE.into()),
        compared_at: 0,
        updated_at: 0,
        named_by_files: false,
        first_year: None,
        dated_earlier: false,
        decided: Decided::default(),
        accept_asked_by: None,
        credits_settled: settled,
    };
    let owed = Some(RELEASE.to_owned());
    assert_eq!(
        credits::credits_owed(Some(&recorded(Applied, false)), true),
        owed
    );
    assert_eq!(
        credits::credits_owed(Some(&recorded(Applied, true)), true),
        None
    );
    assert_eq!(
        credits::credits_owed(Some(&recorded(Applied, false)), false),
        None
    );
    for state in [Confident, Pending, NoMatch, Rejected] {
        assert_eq!(
            credits::credits_owed(Some(&recorded(state, false)), true),
            None
        );
    }
    assert_eq!(credits::credits_owed(None, true), None);
}

/// What vouches for an artist is a release crediting it alone under the name
/// its row has here, and nothing looser: the album's own credit as its files
/// write it may be another artist's row.
#[test]
fn a_release_vouches_only_for_the_artist_it_credits_alone_under_its_name() {
    let release = |credits: &[&str]| -> waveflow_core::metadata::musicbrainz::Release {
        let credits: Vec<_> = credits
            .iter()
            .enumerate()
            .map(|(index, name)| {
                serde_json::json!({
                    "name": name,
                    "artist": {
                        "id": format!("00000000-0000-4000-8000-{:012}", index + 1),
                        "name": name,
                    },
                })
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "id": "00000000-0000-4000-8000-000000000099",
            "title": "Back in Black",
            "artist-credit": credits,
            "media": [],
        }))
        .expect("a release")
    };
    let first = "00000000-0000-4000-8000-000000000001";
    let alone = release(&["AC/DC"]);
    assert_eq!(
        super::record::credited_alone(Some("AC/DC"), &alone),
        Some(first)
    );
    assert_eq!(
        super::record::credited_alone(Some("ac/dc"), &alone),
        Some(first)
    );
    // Filed under the first half of a credit the tag mapper split.
    assert_eq!(super::record::credited_alone(Some("AC"), &alone), None);
    assert_eq!(super::record::credited_alone(None, &alone), None);
    // Two artists credited together name neither.
    let together = release(&["Zedd", "Alessia Cara"]);
    assert_eq!(super::record::credited_alone(Some("Zedd"), &together), None);
    // Names with no letter in them all read alike, and vouch for nobody.
    assert_eq!(
        super::record::credited_alone(Some("???"), &release(&["!!!"])),
        None
    );
}
