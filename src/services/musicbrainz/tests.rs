//! What moves an album's signature, and what an album is asked when it is due.

use super::album::{Album, TrackRow};
use super::pass::{due, Ask, Outage, Recorded, NO_MATCH_RETRY_MS};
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
    let named = |title: &str, artist: Option<&str>| {
        Album::new(
            "album".into(),
            "library".into(),
            title.into(),
            artist.map(str::to_owned),
            vec![one.clone(), two.clone()],
        )
        .signature
    };
    assert_eq!(base.signature, named("Nevermind", Some("Nirvana")));
    assert_ne!(base.signature, named("Nevermind 2", Some("Nirvana")));
    assert_ne!(base.signature, named("Nevermind", None));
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
    };
    assert_eq!(due("same", None, None, now), Some(Ask::Anew));

    // Settled while it reads the same, however old.
    for state in [
        AlbumDecisionState::Applied,
        AlbumDecisionState::Confident,
        AlbumDecisionState::Pending,
        AlbumDecisionState::Rejected,
    ] {
        let old = recorded(state, Some(RELEASE), 0);
        assert_eq!(due("same", None, Some(&old), now), None, "{state:?}");
    }
    let no_match = |at| recorded(AlbumDecisionState::NoMatch, None, at);
    let fresh = no_match(now - NO_MATCH_RETRY_MS + 1);
    assert_eq!(due("same", None, Some(&fresh), now), None);
    let stale = no_match(now - NO_MATCH_RETRY_MS);
    assert_eq!(due("same", None, Some(&stale), now), Some(Ask::Anew));
    assert_eq!(due("moved", None, Some(&fresh), now), Some(Ask::Anew));

    // A confident album that moved is held to its own release, unless its
    // files now name another.
    let confident = recorded(AlbumDecisionState::Confident, Some(RELEASE), now);
    let own = Some(Ask::StillFits(RELEASE.into()));
    assert_eq!(due("moved", None, Some(&confident), now), own);
    assert_eq!(due("moved", Some(RELEASE), Some(&confident), now), own);
    assert_eq!(
        due("moved", Some(OTHER), Some(&confident), now),
        Some(Ask::Anew)
    );
    let pending = recorded(AlbumDecisionState::Pending, Some(RELEASE), now);
    assert_eq!(due("moved", None, Some(&pending), now), Some(Ask::Anew));
    // Left to the step that applies.
    let applied = recorded(AlbumDecisionState::Applied, Some(RELEASE), now);
    assert_eq!(due("moved", None, Some(&applied), now), None);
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
    let order = |album: &str| runtime.failed().get(album).copied();
    for album in ["first", "second", "gone"] {
        runtime.note_failure(album, true);
    }
    assert!(order("first") < order("second"));
    // Failing again, it has waited less than the others.
    runtime.note_failure("first", true);
    assert!(order("first") > order("second"));
    runtime.note_failure("second", false);
    runtime.keep_failures(&["first"].into());
    assert!(order("first").is_some());
    assert_eq!((order("second"), order("gone")), (None, None));
}
