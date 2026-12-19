//! What a match fills, and the rule of what shows (RFC-032 decision 6): the
//! correction, else the file's tag, else the fill. Over real files and real
//! scans, since the rule is the scan's as much as the engine's.

use super::album_fixtures::{instance_set, mbid, release, Shelf};
use super::*;

use uuid::Uuid;
use waveflow_server::config::MusicBrainzFields;
use waveflow_server::services::{AlbumDecisionState, ReviewError, TrackMetadataPatch};

pub(super) const TITLES: [&str; 3] = ["In Bloom", "Lithium", "Polly"];

/// What a member sees of the album and of one of its tracks.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    year: Option<i64>,
    original: Option<String>,
    track_year: Option<i64>,
    display: Option<String>,
    genres: Vec<String>,
    searched: i64,
}

fn filled() -> Shown {
    Shown {
        year: Some(1991),
        original: Some("1991-09-24".into()),
        track_year: Some(1991),
        display: Some("Grunge; Alternative Rock".into()),
        genres: vec!["Alternative Rock".into(), "Grunge".into()],
        searched: 1,
    }
}

fn blank() -> Shown {
    Shown {
        year: None,
        original: None,
        track_year: None,
        display: None,
        genres: vec![],
        searched: 0,
    }
}

/// A library of real files: the album's three tracks, on disk and scanned.
pub(super) struct Crate {
    pub(super) shelf: Shelf,
    pub(super) library: Uuid,
}

impl Crate {
    async fn new(auto_apply: bool) -> Self {
        Self::filling(MusicBrainzFields::ALL, auto_apply).await
    }

    pub(super) async fn filling(fields: MusicBrainzFields, auto_apply: bool) -> Self {
        let shelf = instance_set(|config| {
            config.musicbrainz.enabled = true;
            config.musicbrainz.fields = fields;
            config.musicbrainz.auto_apply = auto_apply;
        })
        .await;
        let library = shelf.library("crate", &[]).await;
        let held = Self { shelf, library };
        for title in TITLES {
            held.write(title, &[]);
        }
        held.scan().await;
        held.knows("1991-09-24");
        held.shelf.enrol(library).await;
        held
    }

    /// The release the files are of, with their length.
    fn knows(&self, first: &str) {
        let mut found = release(1, "Nevermind", "Nirvana", &TITLES);
        for track in found["media"][0]["tracks"].as_array_mut().unwrap() {
            track["length"] = serde_json::json!(100);
        }
        found["release-group"]["first-release-date"] = serde_json::json!(first);
        self.shelf.catalogue.forget();
        self.shelf.catalogue.knows(found);
    }

    /// Writes one track's file, with these tags more.
    pub(super) fn write(&self, title: &str, tags: &[(&str, &str)]) {
        let place = TITLES.iter().position(|known| *known == title).unwrap_or(9);
        let path = self
            .shelf
            .config
            .data_dir
            .join("crate")
            .join(format!("{place}.flac"));
        let mut command = std::process::Command::new("ffmpeg");
        command.args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi"]);
        // Its own tone, so that no two files share their bytes, and a retag
        // is a change of content.
        command.arg("-i").arg(format!(
            "sine=frequency={}:duration=0.1",
            300 + place * 50 + tags.len()
        ));
        let track = (place + 1).to_string();
        let named = [
            ("title", title),
            ("album", "Nevermind"),
            ("artist", "Nirvana"),
            ("track", &track),
        ];
        for (key, value) in named.iter().chain(tags) {
            command.arg("-metadata").arg(format!("{key}={value}"));
        }
        let output = command.args(["-c:a", "flac"]).arg(path).output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    pub(super) async fn scan(&self) {
        let record = self
            .shelf
            .state
            .db
            .library_for_user(self.shelf.owner, self.library)
            .await
            .unwrap()
            .unwrap();
        support::run_scan(&self.shelf.state, self.shelf.owner, record).await;
    }

    pub(super) async fn album(&self) -> Uuid {
        let id: String = sqlx::query_scalar("SELECT id FROM album WHERE title = 'Nevermind'")
            .fetch_one(self.shelf.state.db.pool())
            .await
            .unwrap();
        id.parse().unwrap()
    }

    pub(super) async fn state(&self) -> AlbumDecisionState {
        self.shelf.decision(self.library, "Nevermind").await.state
    }

    pub(super) async fn accept(&self) {
        let shelf = &self.shelf;
        shelf.pass().await;
        let found = shelf.decision(self.library, "Nevermind").await.release;
        let album = shelf
            .state
            .services
            .accept_enrichment_album(
                shelf.owner,
                self.library,
                self.album().await,
                &found.unwrap().id,
            )
            .await
            .unwrap();
        assert_eq!(album.state, AlbumDecisionState::Applied);
        assert!(album.filled && album.decided_at.is_some());
    }

    pub(super) async fn undo(&self) {
        let shelf = &self.shelf;
        let album = shelf
            .state
            .services
            .undo_enrichment_album(shelf.owner, self.library, self.album().await, &mbid(1))
            .await
            .unwrap();
        assert_eq!(album.state, AlbumDecisionState::Rejected);
        assert!(!album.filled);
        let left: i64 = sqlx::query_scalar(
            "SELECT (SELECT COUNT(*) FROM musicbrainz_album_fill) \
               + (SELECT COUNT(*) FROM musicbrainz_track_fill)",
        )
        .fetch_one(shelf.state.db.pool())
        .await
        .unwrap();
        assert_eq!(left, 0);
    }

    async fn correct(&self, title: &str, genres: Option<Vec<String>>) {
        let track = self.shelf.track(title).await;
        self.shelf
            .state
            .services
            .set_track_metadata(
                self.shelf.owner,
                track,
                TrackMetadataPatch {
                    genres: Some(genres),
                    ..TrackMetadataPatch::default()
                },
                None,
            )
            .await
            .unwrap();
    }

    async fn shown(&self, title: &str) -> Shown {
        let pool = self.shelf.state.db.pool();
        let (id, track_year, display, year, original): (
            String,
            Option<i64>,
            Option<String>,
            Option<i64>,
            Option<String>,
        ) = sqlx::query_as(
            "SELECT t.id, t.year, t.genre_display, al.year, al.original_release_date \
             FROM track t JOIN album al ON al.id = t.album_id WHERE t.title = ?",
        )
        .bind(title)
        .fetch_one(pool)
        .await
        .unwrap();
        let genres = sqlx::query_scalar(
            "SELECT g.name FROM track_genre tg JOIN genre g ON g.id = tg.genre_id \
             WHERE tg.track_id = ? ORDER BY g.name",
        )
        .bind(&id)
        .fetch_all(pool)
        .await
        .unwrap();
        let searched = sqlx::query_scalar(
            "SELECT COUNT(*) FROM track_fts WHERE track_fts MATCH 'genres:grunge' AND track_id = ?",
        )
        .bind(&id)
        .fetch_one(pool)
        .await
        .unwrap();
        Shown {
            year,
            original,
            track_year,
            display,
            genres,
            searched,
        }
    }

    /// What the library's feed gained since the last look, sorted.
    pub(super) async fn announced(&self) -> Vec<(String, String)> {
        let pool = self.shelf.state.db.pool();
        let mut events: Vec<(String, String)> = sqlx::query_as(
            "SELECT e.entity_type, COALESCE(t.title, al.title) FROM library_event e \
             LEFT JOIN track t ON t.id = e.entity_id LEFT JOIN album al ON al.id = e.entity_id \
             WHERE e.action = 'upsert'",
        )
        .fetch_all(pool)
        .await
        .unwrap();
        sqlx::query("DELETE FROM library_event")
            .execute(pool)
            .await
            .unwrap();
        events.sort();
        events
    }
}

pub(super) fn everything() -> Vec<(String, String)> {
    [
        ("album", "Nevermind"),
        ("track", "In Bloom"),
        ("track", "Lithium"),
        ("track", "Polly"),
    ]
    .map(|(kind, title)| (kind.into(), title.into()))
    .to_vec()
}

#[tokio::test]
async fn accepting_fills_the_gaps_and_undoing_empties_them() {
    let held = Crate::new(false).await;
    held.shelf.pass().await;
    assert_eq!(held.state().await, AlbumDecisionState::Confident);
    assert_eq!(held.shown("Lithium").await, blank());
    held.announced().await;

    held.accept().await;
    for title in TITLES {
        assert_eq!(held.shown(title).await, filled(), "{title}");
    }
    assert_eq!(held.announced().await, everything());

    held.undo().await;
    for title in TITLES {
        assert_eq!(held.shown(title).await, blank(), "{title}");
    }
    assert_eq!(held.announced().await, everything());
    // Refused, it is not taken up again.
    assert_eq!(held.shelf.pass().await, Default::default());
    assert_eq!(held.shown("Lithium").await, blank());
}

/// A field with a value keeps it, the album's and a track's, and taking the
/// match back leaves it.
#[tokio::test]
async fn a_tag_is_never_written_over() {
    let held = Crate::new(false).await;
    held.write("Lithium", &[("date", "1992"), ("genre", "Rock")]);
    held.scan().await;
    held.accept().await;
    let tagged = Shown {
        year: Some(1992),
        original: Some("1991-09-24".into()),
        track_year: Some(1992),
        display: Some("Rock".into()),
        genres: vec!["Rock".into()],
        searched: 0,
    };
    assert_eq!(held.shown("Lithium").await, tagged);
    assert_eq!(held.shown("Polly").await.genres, filled().genres);
    held.undo().await;
    let after = Shown {
        original: None,
        ..tagged
    };
    assert_eq!(held.shown("Lithium").await, after);
    assert_eq!(held.shown("Polly").await.genres, blank().genres);
    assert_eq!(held.shown("Polly").await.year, Some(1992));
}

/// A scan of a changed file writes the fill back where the file still has
/// nothing, and a tag that came to equal it is the file's from then on.
#[tokio::test]
async fn a_scan_keeps_the_fill_and_gives_way_to_a_tag() {
    let held = Crate::new(false).await;
    held.accept().await;
    held.write("Lithium", &[("comment", "ripped again")]);
    held.scan().await;
    assert_eq!(held.shown("Lithium").await, filled());

    let equal = [("date", "1991"), ("genre", "Grunge; Alternative Rock")];
    held.write("Lithium", &equal);
    held.scan().await;
    assert_eq!(held.shown("Lithium").await, filled());
    held.undo().await;
    let the_files_own = Shown {
        original: None,
        ..filled()
    };
    assert_eq!(held.shown("Lithium").await, the_files_own);
    let other = held.shown("Polly").await;
    assert_eq!((other.track_year, other.display), (None, None));
}

/// The tag gone again, the fill it covered is back: it was kept all along.
#[tokio::test]
async fn a_tag_that_goes_uncovers_the_fill() {
    let held = Crate::new(false).await;
    held.accept().await;
    held.write("Lithium", &[("genre", "Rock")]);
    held.scan().await;
    assert_eq!(held.shown("Lithium").await.genres, ["Rock"]);
    held.write("Lithium", &[]);
    held.scan().await;
    assert_eq!(held.shown("Lithium").await, filled());
    // Put back by a scan, it is a fill still, and undone like one.
    held.undo().await;
    assert_eq!(held.shown("Lithium").await, blank());
}

/// The RFC's own test: a correction covers the fill, removing it brings the
/// fill back, and an empty list is a correction like another.
#[tokio::test]
async fn removing_a_correction_brings_the_fill_back() {
    let held = Crate::new(false).await;
    held.accept().await;
    let in_catalog = || async {
        let track = held.shelf.track("Lithium").await.to_string();
        let marked: (bool, Option<String>) = sqlx::query_as(
            "SELECT genres_in_catalog, genres_json FROM musicbrainz_track_fill WHERE track_id = ?",
        )
        .bind(track)
        .fetch_one(held.shelf.state.db.pool())
        .await
        .unwrap();
        assert!(marked.1.is_some());
        marked.0
    };
    assert!(in_catalog().await);
    for correction in [vec!["Punk".to_owned()], vec![]] {
        held.correct("Lithium", Some(correction.clone())).await;
        assert_eq!(held.shown("Lithium").await.genres, correction);
        assert!(!in_catalog().await);
        held.correct("Lithium", None).await;
        assert_eq!(held.shown("Lithium").await, filled());
    }
    // One made over the fill is not the fill's to take back.
    held.correct("Lithium", Some(vec!["Punk".into()])).await;
    held.undo().await;
    assert_eq!(held.shown("Lithium").await.genres, ["Punk"]);
    held.correct("Lithium", None).await;
    assert_eq!(held.shown("Lithium").await, blank());
}

/// A correction made before the match keeps what it says, and the match is
/// what shows once it is removed.
#[tokio::test]
async fn a_correction_made_first_is_left_alone() {
    for correction in [vec!["Punk".to_owned()], vec![]] {
        let held = Crate::new(false).await;
        held.correct("Lithium", Some(correction.clone())).await;
        held.accept().await;
        // Saying a track has no genre is not leaving it out.
        assert_eq!(held.shown("Lithium").await.genres, correction);
        held.correct("Lithium", None).await;
        assert_eq!(held.shown("Lithium").await, filled());
    }
}

/// A file retagged into another album takes nothing with it.
#[tokio::test]
async fn a_track_that_leaves_the_album_leaves_its_fill() {
    let held = Crate::new(false).await;
    held.accept().await;
    let path = held.shelf.config.data_dir.join("crate/1.flac");
    support::write_tagged_flac(&path, "Lithium", "Elsewhere", 700);
    held.scan().await;
    assert_eq!(held.shown("Lithium").await, blank());
    let fills: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM musicbrainz_track_fill")
        .fetch_one(held.shelf.state.db.pool())
        .await
        .unwrap();
    assert_eq!(fills, 2);
}

/// And one that comes back before any pass has looked is filled again: the
/// album then reads as it did, and must be due all the same.
#[tokio::test]
async fn a_track_that_comes_back_is_filled_again() {
    let held = Crate::new(false).await;
    held.accept().await;
    let path = held.shelf.config.data_dir.join("crate/1.flac");
    support::write_tagged_flac(&path, "Lithium", "Elsewhere", 700);
    held.scan().await;
    held.write("Lithium", &[]);
    held.scan().await;
    assert_eq!(held.shown("Lithium").await.genres, blank().genres);
    assert_eq!(held.shelf.pass().await.applied, 1);
    assert_eq!(held.shown("Lithium").await, filled());
}

/// MusicBrainz merges releases, and answers for the one that went with the one
/// that stayed. That is the album's own release still.
#[tokio::test]
async fn a_merged_release_is_still_the_albums_own() {
    let held = Crate::new(false).await;
    held.accept().await;
    let mut merged = release(2, "Nevermind", "Nirvana", &TITLES);
    for track in merged["media"][0]["tracks"].as_array_mut().unwrap() {
        track["length"] = serde_json::json!(100);
    }
    merged["answers-to"] = serde_json::json!(mbid(1));
    held.shelf.catalogue.forget();
    held.shelf.catalogue.knows(merged);
    held.write("Polly", &[("track", "4")]);
    held.scan().await;
    assert_eq!(held.shelf.pass().await.applied, 1);
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.state, AlbumDecisionState::Applied);
    assert_eq!(album.release.unwrap().id, mbid(2));
    let by: Option<String> =
        sqlx::query_scalar("SELECT decided_by FROM musicbrainz_album_decision")
            .fetch_one(held.shelf.state.db.pool())
            .await
            .unwrap();
    assert_eq!(by, Some(held.shelf.owner.to_string()));
}

/// Another release the files come to name is applied by the server's setting,
/// not by whoever accepted the one before.
#[tokio::test]
async fn another_release_is_not_the_decision_of_who_accepted_the_first() {
    let mut held = Crate::new(false).await;
    held.accept().await;
    let mut second = release(2, "Nevermind", "Nirvana", &TITLES);
    for track in second["media"][0]["tracks"].as_array_mut().unwrap() {
        track["length"] = serde_json::json!(100);
    }
    held.shelf.catalogue.knows(second);
    held.shelf
        .restart(|config| config.musicbrainz.auto_apply = true)
        .await;
    sqlx::query("UPDATE track SET musicbrainz_release_id = ?")
        .bind(mbid(2))
        .execute(held.shelf.state.db.pool())
        .await
        .unwrap();
    assert_eq!(held.shelf.pass().await.applied, 1);
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.release.unwrap().id, mbid(2));
    let by: Option<String> =
        sqlx::query_scalar("SELECT decided_by FROM musicbrainz_album_decision")
            .fetch_one(held.shelf.state.db.pool())
            .await
            .unwrap();
    assert_eq!(by, None);
}

/// The editor shows what the file says beside a correction. A year a match
/// filled is not that.
#[tokio::test]
async fn a_filled_year_is_not_shown_as_the_files() {
    let held = Crate::new(false).await;
    held.accept().await;
    let shelf = &held.shelf;
    let lithium = shelf.track("Lithium").await;
    let read = || shelf.state.services.track_overrides(shelf.owner, lithium);
    assert_eq!(held.shown("Lithium").await.track_year, Some(1991));
    assert_eq!(read().await.unwrap().source.year, None);
    held.write("Lithium", &[("date", "1992")]);
    held.scan().await;
    assert_eq!(read().await.unwrap().source.year, Some(1992));
}

/// A field taken off the operator's list is filled nowhere new, and what it
/// gave before is not taken away.
#[tokio::test]
async fn narrowing_the_fields_takes_nothing_back() {
    let mut held = Crate::new(false).await;
    std::fs::remove_file(held.shelf.config.data_dir.join("crate/2.flac")).unwrap();
    held.scan().await;
    held.accept().await;
    held.shelf
        .restart(|config| config.musicbrainz.fields.genres = false)
        .await;
    held.write("Polly", &[]);
    held.scan().await;
    assert_eq!(held.shelf.pass().await.applied, 1);
    assert_eq!(held.shown("Lithium").await, filled());
    let polly = held.shown("Polly").await;
    assert_eq!((polly.track_year, polly.display), (Some(1991), None));
    held.shelf
        .restart(|config| {
            config.musicbrainz.fields = MusicBrainzFields {
                dates: false,
                ..MusicBrainzFields::ALL
            };
        })
        .await;
    held.write("Polly", &[("track", "4")]);
    held.scan().await;
    assert_eq!(held.shelf.pass().await.applied, 1);
    assert_eq!(held.shown("Polly").await, filled());

    // Nor from a track that the accepted release has no more.
    let mut shorter = release(1, "Nevermind", "Nirvana", &["In Bloom", "Lithium"]);
    for track in shorter["media"][0]["tracks"].as_array_mut().unwrap() {
        track["length"] = serde_json::json!(100);
    }
    held.shelf.catalogue.forget();
    held.shelf.catalogue.knows(shorter);
    let polly = held.shelf.track("Polly").await;
    held.shelf.retitle(polly, "Wholly unlike the others").await;
    assert_eq!(held.shelf.pass().await.pending, 1);
    held.accept().await;
    let polly = held.shown("Polly").await;
    assert_eq!((polly.track_year, polly.display), (Some(1991), None));
}

/// A genre the library already writes one way is not renamed by a match that
/// writes it another.
#[tokio::test]
async fn a_fill_does_not_rename_a_genre_of_the_library() {
    let held = Crate::new(false).await;
    held.write("Polly", &[("genre", "GRUNGE")]);
    held.scan().await;
    held.accept().await;
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM genre ORDER BY name")
        .fetch_all(held.shelf.state.db.pool())
        .await
        .unwrap();
    assert_eq!(names, ["Alternative Rock", "GRUNGE"]);
    assert_eq!(
        held.shown("Lithium").await.display.as_deref(),
        Some("GRUNGE; Alternative Rock")
    );
}

/// With the operator's setting a sure match is applied by the pass, and reaches
/// a track that arrives later.
#[tokio::test]
async fn auto_apply_fills_on_its_own_and_follows_the_album() {
    let held = Crate::new(true).await;
    std::fs::remove_file(held.shelf.config.data_dir.join("crate/2.flac")).unwrap();
    held.scan().await;
    assert_eq!(held.shelf.pass().await.applied, 1);
    assert_eq!(held.shown("Lithium").await, filled());
    assert_eq!(held.shown("Polly").await.genres, blank().genres);
    held.write("Polly", &[]);
    held.scan().await;
    assert_eq!(held.shelf.pass().await.applied, 1);
    assert_eq!(held.shown("Polly").await, filled());
    assert_eq!(held.shelf.pass().await, Default::default());

    // What the server applied itself can be taken back like the rest, and the
    // setting does not put it back, whatever happens to the album.
    held.undo().await;
    let polly = held.shelf.track("Polly").await;
    held.shelf.retitle(polly, "Polly (remastered)").await;
    held.shelf.retitle(polly, "Polly").await;
    held.write("Polly", &[("track", "4")]);
    held.scan().await;
    assert_eq!(held.shelf.pass().await.applied, 0);
    assert_eq!(held.state().await, AlbumDecisionState::Rejected);
    assert_eq!(held.shown("Lithium").await, blank());
}

/// Files older than the record are of another record: the match waits for
/// someone, whatever the setting, and is applied when they say so.
#[tokio::test]
async fn an_album_dated_before_the_record_waits() {
    let held = Crate::new(true).await;
    held.knows("2000-10-23");
    held.write("Lithium", &[("date", "1999")]);
    held.scan().await;
    let pass = held.shelf.pass().await;
    assert_eq!((pass.applied, pass.pending), (0, 1));
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.pending_reason.as_deref(), Some("dated_earlier"));
    assert_eq!(album.year, Some(1999));
    held.accept().await;
    let shown = held.shown("Polly").await;
    assert_eq!((shown.year, shown.track_year), (Some(1999), Some(2000)));

    // The year a match filled is not the files', and casts no doubt on a
    // release found later.
    let held = Crate::new(true).await;
    held.shelf.pass().await;
    let polly = held.shelf.track("Polly").await;
    held.shelf.retitle(polly, "Something else entirely").await;
    assert_eq!(held.shelf.pass().await.pending, 1);
    held.knows("1995");
    held.shelf.retitle(polly, "Polly").await;
    assert_eq!(held.shelf.pass().await.applied, 1);
    let shown = held.shown("Lithium").await;
    assert_eq!((shown.year, shown.track_year), (Some(1995), Some(1995)));
    assert_eq!(shown.original.as_deref(), Some("1995"));
}

/// A year that arrives while MusicBrainz is being asked, or after, is held
/// against the release like one that was there.
#[tokio::test]
async fn a_year_learned_late_is_held_against_the_release_too() {
    for while_asked in [true, false] {
        let held = Crate::new(while_asked).await;
        held.knows("2000-10-23");
        let dated = |to: i64| {
            let pool = held.shelf.state.db.pool().clone();
            async move {
                sqlx::query("UPDATE track SET year = ? WHERE title = 'Lithium'")
                    .bind(to)
                    .execute(&pool)
                    .await
                    .unwrap();
            }
        };
        if while_asked {
            held.shelf.catalogue.close();
            let services = held.shelf.state.services.clone();
            let running = tokio::spawn(async move { services.enrich_due_albums().await.unwrap() });
            held.shelf.catalogue.wait_until_asked().await;
            dated(1999).await;
            held.shelf.catalogue.open();
            let pass = running.await.unwrap();
            assert_eq!((pass.applied, pass.dropped, pass.pending), (0, 1, 1));
        } else {
            assert_eq!(held.shelf.pass().await.confident, 1);
            dated(1999).await;
            assert_eq!(held.shelf.pass().await.pending, 1);
        }
        let album = held.shelf.decision(held.library, "Nevermind").await;
        assert_eq!(album.pending_reason.as_deref(), Some("dated_earlier"));
        // And the year put right lifts the doubt.
        dated(2000).await;
        let pass = held.shelf.pass().await;
        assert_eq!(pass.applied + pass.confident, 1);
    }
}

/// The album's year is its latest track's, whichever file was read last: an old
/// song on a later record casts no doubt on it, and touching one file moves
/// nothing.
#[tokio::test]
async fn the_years_of_the_tracks_are_weighed_together() {
    let held = Crate::new(false).await;
    held.knows("2000-10-23");
    held.write("Lithium", &[("date", "1965")]);
    held.write("Polly", &[("date", "2001")]);
    held.scan().await;
    assert_eq!(held.shelf.pass().await.confident, 1);
    held.write("Lithium", &[("date", "1965"), ("comment", "ripped again")]);
    held.scan().await;
    // The last file read is the album's own year, and not what is weighed.
    assert_eq!(held.shown("Polly").await.year, Some(1965));
    assert_eq!(held.shelf.pass().await, Default::default());
    assert_eq!(held.state().await, AlbumDecisionState::Confident);
}

/// An applied album its release no longer fits waits again, with what it was
/// given until someone decides.
#[tokio::test]
async fn an_album_that_no_longer_fits_keeps_its_fill_until_undone() {
    let held = Crate::new(true).await;
    held.shelf.pass().await;
    let polly = held.shelf.track("Polly").await;
    held.shelf.retitle(polly, "Something else entirely").await;
    assert_eq!(held.shelf.pass().await.pending, 1);
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.state, AlbumDecisionState::Pending);
    assert_eq!(album.pending_reason.as_deref(), Some("no_longer_confident"));
    assert!(album.filled);
    assert_eq!(held.shown("Lithium").await, filled());

    // The release gone from MusicBrainz too, nothing is lost track of.
    held.shelf.catalogue.forget();
    held.shelf.retitle(polly, "Something else again").await;
    held.shelf.pass().await;
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.state, AlbumDecisionState::Pending);
    assert!(album.filled && album.release.is_some());
    held.undo().await;
    assert_eq!(held.shown("Lithium").await, blank());
}

/// Only the fields the operator names are filled, by a person too.
#[tokio::test]
async fn a_field_left_out_is_never_filled() {
    let none = MusicBrainzFields {
        genres: false,
        dates: false,
        ..MusicBrainzFields::ALL
    };
    let (genres, dates) = (true, true);
    for (fields, expected) in [
        (
            MusicBrainzFields { genres, ..none },
            (None, Some("Grunge; Alternative Rock")),
        ),
        (MusicBrainzFields { dates, ..none }, (Some(1991), None)),
    ] {
        let held = Crate::filling(fields, false).await;
        held.accept().await;
        let shown = held.shown("Lithium").await;
        assert_eq!(
            (shown.track_year, shown.display.as_deref()),
            expected,
            "{fields:?}"
        );
        assert_eq!(shown.year, expected.0);
        assert_eq!(shown.original.is_some(), expected.0.is_some());
    }
}

/// A file that was away when the album was filled anew does not come back with
/// what the release said before, the enrichment off or not.
#[tokio::test]
async fn a_track_that_was_away_keeps_only_what_still_holds() {
    let held = Crate::new(true).await;
    held.shelf.pass().await;
    let path = held.shelf.config.data_dir.join("crate/2.flac");
    let kept = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    held.scan().await;
    held.knows("1995");
    assert_eq!(held.shelf.pass().await.applied, 1);
    assert_eq!(held.shown("Lithium").await.track_year, Some(1995));
    held.shelf
        .state
        .services
        .set_library_enrichment(held.shelf.owner, held.library, false)
        .await
        .unwrap();
    std::fs::write(&path, kept).unwrap();
    held.scan().await;
    let polly = held.shown("Polly").await;
    assert_eq!(polly.track_year, None);
    assert_eq!(polly.genres, filled().genres);
}

/// And with every one of them away, when no list shows the album any more.
#[tokio::test]
async fn an_album_whose_files_are_all_away_is_undone_too() {
    let held = Crate::new(false).await;
    held.accept().await;
    sqlx::query("UPDATE track SET is_available = 0")
        .execute(held.shelf.state.db.pool())
        .await
        .unwrap();
    assert!(held.shelf.decisions(held.library).await.is_empty());
    held.undo().await;
    for title in TITLES {
        assert_eq!(held.shown(title).await, blank(), "{title}");
    }
}

/// Undone while its files are away, the album does not come back filled.
#[tokio::test]
async fn undoing_reaches_the_tracks_that_are_away() {
    let held = Crate::new(false).await;
    held.accept().await;
    let path = held.shelf.config.data_dir.join("crate/2.flac");
    let kept = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    held.scan().await;
    held.undo().await;
    std::fs::write(&path, kept).unwrap();
    held.scan().await;
    assert_eq!(held.shown("Polly").await, blank());
    let shown = mbid(1);
    let again = held.shelf.state.services.undo_enrichment_album(
        held.shelf.owner,
        held.library,
        held.album().await,
        &shown,
    );
    assert!(matches!(again.await, Err(ReviewError::NotWaiting)));
}
