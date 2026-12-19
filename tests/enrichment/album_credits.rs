//! The credits a match gives a track (RFC-032 decision 6, step 5): names kept
//! beside the catalogue, given with the match and taken back with it, and
//! given late to an album that was applied before they were kept.

use super::album_fills::{everything, Crate, TITLES};
use super::album_fixtures::{instance_set, mbid, nevermind, release, Record};
use super::*;

use waveflow_server::config::MusicBrainzFields;
use waveflow_server::services::{AlbumDecisionState, EnrichmentPass, MusicBrainzCredit};

/// A relationship of a recording, or of its work, to an artist.
fn by(role: &str, name: &str, artist: u32, attributes: &[&str]) -> serde_json::Value {
    serde_json::json!({
        "type": role,
        "target-type": "artist",
        "attributes": attributes,
        "artist": {"id": mbid(artist), "name": name},
    })
}

/// The release of the crate's files with who made it: every track written by
/// Kurt Cobain and produced by Butch Vig, the first two with a drummer, and
/// the last, which has none, with whatever `on_polly` adds.
fn credited_release(on_polly: &[serde_json::Value]) -> serde_json::Value {
    let mut found = release(1, "Nevermind", "Nirvana", &TITLES);
    for (index, track) in found["media"][0]["tracks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        track["length"] = serde_json::json!(100);
        // The work comes after the producer here, and before it in what is
        // kept: the writers of a song are read first.
        let mut relations = vec![
            by("producer", "Butch Vig", 7001, &[]),
            serde_json::json!({
                "type": "performance",
                "target-type": "work",
                "work": {
                    "id": mbid(7100 + index as u32),
                    "title": "the song",
                    "relations": [by("composer", "Kurt Cobain", 7002, &[])],
                },
            }),
        ];
        if index < 2 {
            relations.push(by("instrument", "Dave Grohl", 7003, &["drums (drum set)"]));
        } else {
            relations.extend(on_polly.iter().cloned());
        }
        track["recording"]["relations"] = serde_json::json!(relations);
    }
    found
}

fn credit(role: &str, name: &str, artist: u32, detail: Option<&str>) -> MusicBrainzCredit {
    MusicBrainzCredit {
        role: role.into(),
        name: name.into(),
        detail: detail.map(str::to_owned),
        artist_mbid: Some(mbid(artist)),
    }
}

fn with_a_drummer() -> Vec<MusicBrainzCredit> {
    vec![
        credit("composer", "Kurt Cobain", 7002, None),
        credit("producer", "Butch Vig", 7001, None),
        credit("instrument", "Dave Grohl", 7003, Some("drums (drum set)")),
    ]
}

fn without() -> Vec<MusicBrainzCredit> {
    with_a_drummer()[..2].to_vec()
}

fn tracks() -> Vec<(String, String)> {
    everything()[1..].to_vec()
}

impl Crate {
    /// A crate whose release credits people, filling `fields`.
    async fn crediting(fields: MusicBrainzFields) -> Self {
        let held = Self::filling(fields, false).await;
        held.credits(&[]);
        held
    }

    fn credits(&self, on_polly: &[serde_json::Value]) {
        self.shelf.catalogue.forget();
        self.shelf.catalogue.knows(credited_release(on_polly));
    }

    async fn credited(&self, title: &str) -> Vec<MusicBrainzCredit> {
        let track = self.shelf.track(title).await;
        self.shelf
            .state
            .services
            .track_musicbrainz_credits(self.shelf.owner, track)
            .await
            .unwrap()
    }

    /// Everything of the decision a catch-up must leave as it found it.
    async fn standing(&self) -> (String, Option<String>, Option<i64>, i64, i64) {
        sqlx::query_as(
            "SELECT state, decided_by, decided_at, compared_at, updated_at \
             FROM musicbrainz_album_decision",
        )
        .fetch_one(self.shelf.state.db.pool())
        .await
        .unwrap()
    }

    async fn count(&self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(self.shelf.state.db.pool())
            .await
            .unwrap()
    }
}

/// Accepting gives each track the credits of the recording it pairs with, in
/// the order they are read; undoing takes them back. Each track is announced
/// once, for its year and genres and its credits together.
#[tokio::test]
async fn accepting_credits_the_tracks_and_undoing_takes_the_credits_back() {
    let held = Crate::crediting(MusicBrainzFields::ALL).await;
    let artists = held.count("SELECT COUNT(*) FROM artist").await;
    let tagged = held.count("SELECT COUNT(*) FROM track_credit").await;
    held.shelf.pass().await;
    // Found, and not applied: nothing is given before someone says so.
    assert_eq!(held.state().await, AlbumDecisionState::Confident);
    assert!(held.credited("Lithium").await.is_empty());
    // What the review says the match would give: somebody on each track.
    let found = held.shelf.decision(held.library, "Nevermind").await.release;
    assert_eq!(found.unwrap().credited_tracks, Some(3));
    held.announced().await;

    held.accept().await;
    assert_eq!(held.credited("In Bloom").await, with_a_drummer());
    assert_eq!(held.credited("Lithium").await, with_a_drummer());
    assert_eq!(held.credited("Polly").await, without());
    assert_eq!(held.announced().await, everything());
    // Names, and nothing more: no artist of the library is made of one, and
    // what the files credit is the scan's.
    assert_eq!(held.count("SELECT COUNT(*) FROM artist").await, artists);
    assert_eq!(
        held.count("SELECT COUNT(*) FROM track_credit").await,
        tagged
    );
    // Given, it is not asked for again.
    held.shelf.catalogue.asked();
    assert_eq!(held.shelf.pass().await, EnrichmentPass::default());
    assert!(held.shelf.catalogue.asked().is_empty());

    held.undo().await;
    for title in TITLES {
        assert!(held.credited(title).await.is_empty(), "{title}");
    }
    assert_eq!(
        held.count("SELECT COUNT(*) FROM musicbrainz_track_credit")
            .await,
        0
    );
    assert_eq!(held.announced().await, everything());
}

/// What Properties reads: the track's own route, the credits under their own
/// name and the file's contributors beside them, as they were.
#[tokio::test]
async fn the_track_answers_its_credits_beside_the_files_own() {
    let held = Crate::crediting(MusicBrainzFields::ALL).await;
    let track = held.shelf.track("Lithium").await;
    let path = format!("/api/v2/tracks/{track}");
    let (status, before) = held.shelf.call("GET", &path, &held.shelf.token, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(before["musicbrainz_credits"], serde_json::json!([]));

    held.accept().await;
    let (_, after) = held.shelf.call("GET", &path, &held.shelf.token, None).await;
    assert_eq!(
        after["musicbrainz_credits"],
        serde_json::json!([
            {"role": "composer", "name": "Kurt Cobain", "detail": null, "artist_mbid": mbid(7002)},
            {"role": "producer", "name": "Butch Vig", "detail": null, "artist_mbid": mbid(7001)},
            {
                "role": "instrument",
                "name": "Dave Grohl",
                "detail": "drums (drum set)",
                "artist_mbid": mbid(7003),
            },
        ])
    );
    assert_eq!(after["contributors"], before["contributors"]);
    assert_eq!(after["artists"], before["artists"]);

    // Somebody who is not of the library reads nothing of it: the track is
    // not theirs to see, and its credits are asked for as theirs too.
    let stranger = held.shelf.somebody("stranger", held.library, None).await;
    let (status, _) = held.shelf.call("GET", &path, &stranger, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let outsider: String = sqlx::query_scalar("SELECT id FROM account WHERE username = 'stranger'")
        .fetch_one(held.shelf.state.db.pool())
        .await
        .unwrap();
    let theirs = held
        .shelf
        .state
        .services
        .track_musicbrainz_credits(outsider.parse().unwrap(), track)
        .await
        .unwrap();
    assert!(theirs.is_empty());

    // The contract names the field, and the list of songs does not carry it.
    let (_, document) = held
        .shelf
        .call("GET", "/openapi.json", &held.shelf.token, None)
        .await;
    let schemas = &document["components"]["schemas"];
    assert!(schemas["MusicBrainzCredit"]["properties"]["role"].is_object());
    assert!(schemas["SongItem"]["properties"]["musicbrainz_credits"].is_null());
}

/// With `credits` left out of the fields a match gives none, and no pass goes
/// looking for them. Put back, an album applied meanwhile is given its
/// credits and nothing else of it is touched: one request, three tracks
/// announced, no album, and a decision that stands exactly as it stood.
#[tokio::test]
async fn an_album_applied_without_credits_is_given_them_later() {
    let mut held = Crate::crediting(MusicBrainzFields {
        credits: false,
        ..MusicBrainzFields::ALL
    })
    .await;
    held.accept().await;
    for title in TITLES {
        assert!(held.credited(title).await.is_empty(), "{title}");
    }
    // The review tells the two apart: the release has credits for the three
    // tracks, and the album carries none of them yet.
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert!(!album.credited);
    assert_eq!(album.release.unwrap().credited_tracks, Some(3));
    held.shelf.catalogue.asked();
    assert_eq!(held.shelf.pass().await, EnrichmentPass::default());
    assert!(held.shelf.catalogue.asked().is_empty());
    let standing = held.standing().await;
    held.announced().await;

    held.shelf
        .restart(|config| config.musicbrainz.fields = MusicBrainzFields::ALL)
        .await;
    assert_eq!(
        held.shelf.pass().await,
        EnrichmentPass {
            credited: 1,
            ..EnrichmentPass::default()
        }
    );
    assert_eq!(held.shelf.catalogue.asked().len(), 1);
    assert_eq!(held.credited("Lithium").await, with_a_drummer());
    assert_eq!(held.credited("Polly").await, without());
    assert_eq!(held.announced().await, tracks());
    assert_eq!(held.standing().await, standing);
    assert!(
        held.shelf
            .decision(held.library, "Nevermind")
            .await
            .credited
    );

    // Once: the next pass has nothing to ask.
    assert_eq!(held.shelf.pass().await, EnrichmentPass::default());
    assert!(held.shelf.catalogue.asked().is_empty());
}

/// An album someone accepted while it was doubtful is applied because they
/// said so. Given its credits later, it is not weighed again: it would read
/// as doubtful still, and lose the standing it was given.
#[tokio::test]
async fn giving_credits_late_does_not_weigh_the_album_again() {
    let mut held = Crate::crediting(MusicBrainzFields {
        credits: false,
        ..MusicBrainzFields::ALL
    })
    .await;
    let polly = held.shelf.track("Polly").await;
    held.shelf.retitle(polly, "Wholly unlike the others").await;
    assert_eq!(held.shelf.pass().await.pending, 1);
    held.accept().await;
    let standing = held.standing().await;

    held.shelf
        .restart(|config| config.musicbrainz.fields = MusicBrainzFields::ALL)
        .await;
    assert_eq!(held.shelf.pass().await.credited, 1);
    assert_eq!(held.state().await, AlbumDecisionState::Applied);
    assert_eq!(held.standing().await, standing);
    assert_eq!(held.credited("Lithium").await, with_a_drummer());
    // The track that pairs with no recording is credited with nothing.
    let unpaired = held
        .shelf
        .state
        .services
        .track_musicbrainz_credits(held.shelf.owner, polly)
        .await
        .unwrap();
    assert!(unpaired.is_empty());
}

/// A release MusicBrainz no longer has gives nothing, and is not asked for
/// at every pass for ever.
#[tokio::test]
async fn a_release_that_is_gone_credits_nothing_and_is_asked_for_once() {
    let mut held = Crate::crediting(MusicBrainzFields {
        credits: false,
        ..MusicBrainzFields::ALL
    })
    .await;
    held.accept().await;
    held.shelf.catalogue.forget();
    held.shelf
        .restart(|config| config.musicbrainz.fields = MusicBrainzFields::ALL)
        .await;
    held.shelf.catalogue.asked();
    assert_eq!(held.shelf.pass().await.credited, 1);
    assert!(held.credited("Lithium").await.is_empty());
    assert_eq!(held.state().await, AlbumDecisionState::Applied);
    held.shelf.catalogue.asked();
    assert_eq!(held.shelf.pass().await, EnrichmentPass::default());
    assert!(held.shelf.catalogue.asked().is_empty());
}

/// When only the credits move, the tracks they moved on are announced and
/// nothing else is: a track that reads as it did, and the album, are not.
#[tokio::test]
async fn a_change_of_credits_alone_announces_the_tracks_it_touched() {
    let held = Crate::crediting(MusicBrainzFields::ALL).await;
    held.accept().await;
    held.announced().await;

    // MusicBrainz has learned who mixed the last track. The album is asked
    // about again because a file of it was renumbered.
    held.credits(&[by("mix", "Andy Wallace", 7004, &[])]);
    held.write("Polly", &[("track", "4")]);
    held.scan().await;
    held.announced().await;
    assert_eq!(held.shelf.pass().await.applied, 1);
    let mut mixed = without();
    mixed.push(credit("mix", "Andy Wallace", 7004, None));
    assert_eq!(held.credited("Polly").await, mixed);
    assert_eq!(held.credited("Lithium").await, with_a_drummer());
    assert_eq!(
        held.announced().await,
        vec![("track".to_owned(), "Polly".to_owned())]
    );
}

/// A file retagged into another album takes its credits no further than its
/// year and its genres: they were said of the first album's release.
#[tokio::test]
async fn a_track_that_leaves_the_album_leaves_its_credits() {
    let held = Crate::crediting(MusicBrainzFields {
        dates: false,
        genres: false,
        ..MusicBrainzFields::ALL
    })
    .await;
    held.accept().await;
    // Credits and no fill: the track carries nothing else of the match.
    assert_eq!(
        held.count("SELECT COUNT(*) FROM musicbrainz_track_fill")
            .await,
        0
    );
    assert_eq!(held.credited("Lithium").await, with_a_drummer());

    let path = held.shelf.config.data_dir.join("crate/1.flac");
    support::write_tagged_flac(&path, "Lithium", "Elsewhere", 700);
    held.scan().await;
    assert!(held.credited("Lithium").await.is_empty());
    assert_eq!(held.credited("In Bloom").await, with_a_drummer());

    // And undoing an album that was given credits alone takes them back.
    held.undo().await;
    assert!(held.credited("In Bloom").await.is_empty());
}

/// A release that is gone says nothing of the album, so it takes nothing
/// from it either: the credits a track already carries of that release stay,
/// as what a match filled does, until someone takes the match back.
#[tokio::test]
async fn a_release_that_is_gone_takes_no_credit_away() {
    let mut held = Crate::crediting(MusicBrainzFields::ALL).await;
    held.accept().await;
    // Applied again with the field left out: the credits stay, and the album
    // is owed them the day the field comes back.
    held.shelf
        .restart(|config| config.musicbrainz.fields.credits = false)
        .await;
    held.write("Polly", &[("track", "4")]);
    held.scan().await;
    assert_eq!(held.shelf.pass().await.applied, 1);
    assert_eq!(held.credited("Lithium").await, with_a_drummer());

    held.shelf.catalogue.forget();
    held.shelf
        .restart(|config| config.musicbrainz.fields = MusicBrainzFields::ALL)
        .await;
    assert_eq!(held.shelf.pass().await.credited, 1);
    assert_eq!(held.credited("Lithium").await, with_a_drummer());
    assert_eq!(held.credited("Polly").await, without());
    assert_eq!(held.shelf.pass().await, EnrichmentPass::default());
}

/// MusicBrainz merges recordings. The release then lists another identifier
/// than the one the track was paired with when the album was applied, and the
/// track is credited all the same, with what it pairs with now.
#[tokio::test]
async fn a_recording_merged_since_is_credited_as_what_it_became() {
    let mut held = Crate::crediting(MusicBrainzFields {
        credits: false,
        ..MusicBrainzFields::ALL
    })
    .await;
    held.accept().await;
    let mut merged = credited_release(&[]);
    merged["media"][0]["tracks"][1]["recording"]["id"] = serde_json::json!(mbid(9999));
    // And it no longer credits anybody on the last track.
    merged["media"][0]["tracks"][2]["recording"]["relations"] = serde_json::json!([]);
    held.shelf.catalogue.forget();
    held.shelf.catalogue.knows(merged);
    held.shelf
        .restart(|config| config.musicbrainz.fields = MusicBrainzFields::ALL)
        .await;
    assert_eq!(held.shelf.pass().await.credited, 1);
    assert_eq!(held.credited("Lithium").await, with_a_drummer());
    assert_eq!(held.credited("In Bloom").await, with_a_drummer());
    // The pair follows the recording: what a manager reads of the match and
    // what the credits are of stay the same recording.
    let paired: Vec<String> = sqlx::query_scalar(
        "SELECT m.recording_id FROM musicbrainz_track_match m \
         JOIN track t ON t.id = m.track_id ORDER BY t.track_number",
    )
    .fetch_all(held.shelf.state.db.pool())
    .await
    .unwrap();
    assert_eq!(paired, [mbid(1500), mbid(9999), mbid(1502)]);
    let score: f64 = sqlx::query_scalar(
        "SELECT m.score FROM musicbrainz_track_match m WHERE m.recording_id = ?",
    )
    .bind(mbid(9999))
    .fetch_one(held.shelf.state.db.pool())
    .await
    .unwrap();
    assert!(score > 0.5 && score <= 1.0, "{score}");
    // What the review says of the release is what was read of it just now:
    // two tracks credited, where three were when the album was compared.
    assert!(held.credited("Polly").await.is_empty());
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.release.unwrap().credited_tracks, Some(2));
    assert!(album.credited);
}

/// An album that was given credits and nothing else still carries something
/// of its match once it no longer fits: it can be undone, which is what takes
/// the credits back.
#[tokio::test]
async fn credits_alone_are_something_to_undo() {
    let held = Crate::crediting(MusicBrainzFields {
        dates: false,
        genres: false,
        ..MusicBrainzFields::ALL
    })
    .await;
    held.accept().await;
    let polly = held.shelf.track("Polly").await;
    held.shelf.retitle(polly, "Something else entirely").await;
    assert_eq!(held.shelf.pass().await.pending, 1);
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.state, AlbumDecisionState::Pending);
    assert!(album.filled);
    assert_eq!(held.credited("Lithium").await, with_a_drummer());

    held.undo().await;
    assert!(held.credited("Lithium").await.is_empty());
}

/// A track whose file is away is not compared when its album is matched, so it
/// keeps what it has. Of the same release that is right. Once the album is
/// matched with another, those credits are the first release's: they go, and
/// do not come back with the file as if the new match had given them.
#[tokio::test]
async fn a_track_that_is_away_keeps_no_credit_of_another_release() {
    let held = Crate::crediting(MusicBrainzFields::ALL).await;
    held.accept().await;
    let polly = held.shelf.track("Polly").await;
    let carried = "SELECT COUNT(*) FROM musicbrainz_track_credit c JOIN track t \
                   ON t.id = c.track_id WHERE t.title = 'Polly'";
    std::fs::remove_file(held.shelf.config.data_dir.join("crate/2.flac")).unwrap();
    held.scan().await;

    // Applied again to the same release, for the two tracks that are there:
    // the one that is away keeps its credits, which are that release's.
    assert_eq!(held.shelf.pass().await.applied, 1);
    assert_eq!(held.count(carried).await, 2);

    // MusicBrainz no longer has that release, and has another of the record.
    let mut other = credited_release(&[]);
    other["id"] = serde_json::json!(mbid(2));
    held.shelf.catalogue.forget();
    held.shelf.catalogue.knows(other);
    held.write("Lithium", &[("track", "5")]);
    held.scan().await;
    held.accept().await;
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.release.unwrap().id, mbid(2));
    assert_eq!(held.credited("Lithium").await, with_a_drummer());
    assert_eq!(held.count(carried).await, 0);

    // Back, the track reads as credited by nobody until a pass has looked.
    held.write("Polly", &[]);
    held.scan().await;
    let back = held
        .shelf
        .state
        .services
        .track_musicbrainz_credits(held.shelf.owner, polly)
        .await
        .unwrap();
    assert!(back.is_empty());
}

/// The same when the other release was applied while `credits` was left out,
/// which keeps what the away track had: the day the field is back, giving the
/// album its credits takes those of the first release away too.
#[tokio::test]
async fn giving_credits_late_drops_those_of_another_release_on_an_away_track() {
    let mut held = Crate::crediting(MusicBrainzFields::ALL).await;
    held.accept().await;
    let carried = "SELECT COUNT(*) FROM musicbrainz_track_credit c JOIN track t \
                   ON t.id = c.track_id WHERE t.title = 'Polly'";
    std::fs::remove_file(held.shelf.config.data_dir.join("crate/2.flac")).unwrap();
    held.scan().await;
    held.shelf
        .restart(|config| config.musicbrainz.fields.credits = false)
        .await;
    let mut other = credited_release(&[]);
    other["id"] = serde_json::json!(mbid(2));
    held.shelf.catalogue.forget();
    held.shelf.catalogue.knows(other);
    held.accept().await;
    // Left out, the field takes nothing back.
    assert_eq!(held.count(carried).await, 2);
    // The tracks that are there keep the first release's too, and the review
    // does not take them for what the release it now shows has given.
    assert_eq!(held.credited("Lithium").await, with_a_drummer());
    assert!(
        !held
            .shelf
            .decision(held.library, "Nevermind")
            .await
            .credited
    );

    held.shelf
        .restart(|config| config.musicbrainz.fields = MusicBrainzFields::ALL)
        .await;
    assert_eq!(held.shelf.pass().await.credited, 1);
    assert_eq!(held.credited("Lithium").await, with_a_drummer());
    assert_eq!(held.count(carried).await, 0);
    assert!(
        held.shelf
            .decision(held.library, "Nevermind")
            .await
            .credited
    );
}

/// And when that other release is gone by then, nothing can be written in
/// their place: the credits of the first release go all the same, from every
/// track, and the tracks that lost them are announced. Left there, they
/// would be read as the word of a release that never gave them.
#[tokio::test]
async fn a_release_that_is_gone_takes_away_the_credits_of_another() {
    let mut held = Crate::crediting(MusicBrainzFields::ALL).await;
    held.accept().await;
    held.shelf
        .restart(|config| config.musicbrainz.fields.credits = false)
        .await;
    let mut other = credited_release(&[]);
    other["id"] = serde_json::json!(mbid(2));
    held.shelf.catalogue.forget();
    held.shelf.catalogue.knows(other);
    held.write("Lithium", &[("track", "5")]);
    held.scan().await;
    held.accept().await;
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.release.unwrap().id, mbid(2));
    assert_eq!(held.credited("Lithium").await, with_a_drummer());

    held.shelf.catalogue.forget();
    held.shelf
        .restart(|config| config.musicbrainz.fields = MusicBrainzFields::ALL)
        .await;
    held.announced().await;
    assert_eq!(held.shelf.pass().await.credited, 1);
    for title in TITLES {
        assert!(held.credited(title).await.is_empty(), "{title}");
    }
    assert_eq!(held.announced().await, tracks());
    assert_eq!(held.shelf.pass().await, EnrichmentPass::default());
}

/// MusicBrainz merges releases, and answers for the one that went with the one
/// that stayed. That is the same release under another name: the credits a
/// track that is away holds from it are kept, and named after it.
#[tokio::test]
async fn a_merged_release_keeps_the_credits_of_a_track_that_is_away() {
    let held = Crate::crediting(MusicBrainzFields::ALL).await;
    held.accept().await;
    std::fs::remove_file(held.shelf.config.data_dir.join("crate/2.flac")).unwrap();
    held.scan().await;
    let mut merged = credited_release(&[]);
    merged["id"] = serde_json::json!(mbid(2));
    merged["answers-to"] = serde_json::json!(mbid(1));
    held.shelf.catalogue.forget();
    held.shelf.catalogue.knows(merged);
    assert_eq!(held.shelf.pass().await.applied, 1);
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.release.unwrap().id, mbid(2));
    let named: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT c.release_id FROM musicbrainz_track_credit c JOIN track t \
         ON t.id = c.track_id WHERE t.title = 'Polly'",
    )
    .fetch_all(held.shelf.state.db.pool())
    .await
    .unwrap();
    assert_eq!(named, [mbid(2)]);
}

/// A release that could not be read is not one that is gone. An answer
/// MusicBrainz refuses, or one too large to take, says nothing of the album:
/// it stays owed its credits, and is given them once the release reads.
#[tokio::test]
async fn a_release_that_is_refused_leaves_the_album_owed() {
    let mut held = Crate::crediting(MusicBrainzFields {
        credits: false,
        ..MusicBrainzFields::ALL
    })
    .await;
    held.accept().await;
    let standing = held.standing().await;
    held.shelf
        .restart(|config| config.musicbrainz.fields = MusicBrainzFields::ALL)
        .await;
    held.shelf.catalogue.fail(&mbid(1), 422);
    let refused = held.shelf.pass().await;
    assert_eq!((refused.credited, refused.failed), (0, 1));
    // The release's own refusal, and no sign that MusicBrainz is down.
    assert!(!refused.unreachable);
    assert!(held.credited("Lithium").await.is_empty());
    assert_eq!(held.standing().await, standing);

    held.shelf.catalogue.mend();
    assert_eq!(held.shelf.pass().await.credited, 1);
    assert_eq!(held.credited("Lithium").await, with_a_drummer());
}

/// The same when a person accepts: a match that waits, asked for under the
/// name its release had, is answered under the one it has now.
#[tokio::test]
async fn accepting_a_merged_release_keeps_the_credits_of_a_track_that_is_away() {
    let held = Crate::crediting(MusicBrainzFields::ALL).await;
    held.accept().await;
    std::fs::remove_file(held.shelf.config.data_dir.join("crate/2.flac")).unwrap();
    held.scan().await;
    // It stops fitting, and waits with what it was given.
    let lithium = held.shelf.track("Lithium").await;
    held.shelf.retitle(lithium, "Something else entirely").await;
    assert_eq!(held.shelf.pass().await.pending, 1);

    let mut merged = credited_release(&[]);
    merged["id"] = serde_json::json!(mbid(2));
    merged["answers-to"] = serde_json::json!(mbid(1));
    held.shelf.catalogue.forget();
    held.shelf.catalogue.knows(merged);
    held.accept().await;
    let album = held.shelf.decision(held.library, "Nevermind").await;
    assert_eq!(album.release.unwrap().id, mbid(2));
    let named: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT c.release_id FROM musicbrainz_track_credit c JOIN track t \
         ON t.id = c.track_id WHERE t.title = 'Polly'",
    )
    .fetch_all(held.shelf.state.db.pool())
    .await
    .unwrap();
    assert_eq!(named, [mbid(2)]);
}

/// An album whose release is refused keeps being owed, and must not keep the
/// first turn for it: it comes after the others, as one that failed does, so
/// that a release that always refuses never stands in front of those that
/// answer.
#[tokio::test]
async fn a_refused_album_takes_its_turn_after_the_others() {
    let mut shelf = instance_set(|config| {
        config.musicbrainz.enabled = true;
        config.musicbrainz.auto_apply = true;
        config.musicbrainz.fields.credits = false;
    })
    .await;
    let bleach = ["Blew", "Floyd", "School"];
    shelf
        .catalogue
        .knows(release(1, "Nevermind", "Nirvana", &TITLES));
    shelf
        .catalogue
        .knows(release(2, "Bleach", "Nirvana", &bleach));
    let records = [
        nevermind(),
        Record {
            title: "Bleach",
            artist: "Nirvana",
            tagged: None,
            titles: &bleach,
        },
    ];
    let library = shelf.library("shelf", &records).await;
    shelf.enrol(library).await;
    assert_eq!(shelf.pass().await.applied, 2);

    shelf
        .restart(|config| config.musicbrainz.fields = MusicBrainzFields::ALL)
        .await;
    shelf.catalogue.fail(&mbid(1), 422);
    let pass = shelf.pass().await;
    assert_eq!((pass.credited, pass.failed), (1, 1));

    // The second album is owed again, as a scan cutting the pass short would
    // have left it. The first was made before it, and would come first.
    sqlx::query(
        "UPDATE musicbrainz_album_decision SET credits_settled = 0 \
         WHERE album_id = (SELECT id FROM album WHERE title = 'Bleach')",
    )
    .execute(shelf.state.db.pool())
    .await
    .unwrap();
    shelf.catalogue.asked();
    shelf.pass().await;
    let asked = shelf.catalogue.asked();
    let order: Vec<u32> = asked
        .iter()
        .filter_map(|path| [1, 2].into_iter().find(|n| path.ends_with(&mbid(*n))))
        .collect();
    assert_eq!(order, [2, 1], "{asked:?}");
}
