//! A playlist's cover: `GET /api/v2/playlists/{id}/cover`, and the
//! `cover_version` every playlist payload carries.
//!
//! The cover is composed for the account that asks, from the covers of the
//! entries that account is shown. What these tests hold is that boundary: the
//! same playlist is a different image to its owner and to a guest, and nothing
//! of a library the reader is not a member of reaches the pixels, the version
//! or the status.

use super::*;

const RED: [u8; 3] = [220, 40, 40];
const GREEN: [u8; 3] = [40, 220, 40];
const BLUE: [u8; 3] = [40, 40, 220];
const YELLOW: [u8; 3] = [220, 220, 40];
const PURPLE: [u8; 3] = [160, 40, 200];

/// Stores a cover of one colour as the scan stores one, a file under its hash
/// and a row naming it, and answers the hash.
async fn store_cover(
    state: &waveflow_server::AppState,
    config: &Config,
    colour: [u8; 3],
) -> String {
    let image = image::RgbImage::from_pixel(96, 96, image::Rgb(colour));
    let mut bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .unwrap();
    let hash = blake3::hash(&bytes).to_hex().to_string();
    std::fs::create_dir_all(&config.artwork_dir).unwrap();
    std::fs::write(config.artwork_dir.join(format!("{hash}.png")), &bytes).unwrap();
    sqlx::query(
        "INSERT INTO artwork (hash, format, source, byte_size, created_at) \
         VALUES (?, 'png', 'embedded', ?, 1)",
    )
    .bind(&hash)
    .bind(bytes.len() as i64)
    .execute(state.db.pool())
    .await
    .unwrap();
    hash
}

async fn set_cover(state: &waveflow_server::AppState, track: uuid::Uuid, hash: &str) {
    sqlx::query("UPDATE track SET artwork_hash=? WHERE id=?")
        .bind(hash)
        .bind(track.to_string())
        .execute(state.db.pool())
        .await
        .unwrap();
}

/// `GET` on the cover of `playlist`, with `token` and an optional validator.
async fn ask_cover(
    router: &axum::Router,
    playlist: &str,
    token: Option<&str>,
    if_none_match: Option<&str>,
) -> axum::response::Response {
    let mut request = Request::builder().uri(format!("/api/v2/playlists/{playlist}/cover"));
    if let Some(token) = token {
        request = request.header("authorization", format!("Bearer {token}"));
    }
    if let Some(validator) = if_none_match {
        request = request.header("if-none-match", validator);
    }
    router
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

/// The cover answered, decoded, with the version its `ETag` names.
async fn cover_of(router: &axum::Router, playlist: &str, token: &str) -> (image::RgbImage, String) {
    let response = ask_cover(router, playlist, Some(token), None).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["content-type"], "image/jpeg");
    assert_eq!(response.headers()["cache-control"], "private, no-cache");
    let version = response.headers()["etag"]
        .to_str()
        .unwrap()
        .trim_matches('"')
        .to_owned();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let cover = image::load_from_memory(&bytes).unwrap().to_rgb8();
    assert_eq!(cover.dimensions(), (640, 640));
    (cover, version)
}

/// Whether the pixel at `(x, y)` is `colour`, as a JPEG keeps a flat colour.
#[track_caller]
fn assert_colour(cover: &image::RgbImage, x: u32, y: u32, colour: [u8; 3]) {
    let pixel = cover.get_pixel(x, y).0;
    assert!(
        pixel
            .iter()
            .zip(colour)
            .all(|(got, want)| got.abs_diff(want) <= 24),
        "({x}, {y}) is {pixel:?}, not {colour:?}"
    );
}

/// The `cover_version` a listing and the opened playlist give `token` for
/// `playlist`, which must be one value.
async fn versions(router: &axum::Router, playlist: &str, token: &str) -> serde_json::Value {
    let listing = json_body(
        send_json(
            router,
            "GET",
            "/api/v2/playlists?include_public=true&summary=true",
            token,
            None,
        )
        .await,
    )
    .await;
    let listed = listing
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == playlist)
        .unwrap_or_else(|| panic!("{playlist} is not listed: {listing}"))["cover_version"]
        .clone();
    let opened = json_body(
        send_json(
            router,
            "GET",
            &format!("/api/v2/playlists/{playlist}"),
            token,
            None,
        )
        .await,
    )
    .await["cover_version"]
        .clone();
    assert_eq!(listed, opened, "a listing and the playlist it opens onto");
    listed
}

/// The owner reaches both libraries and is shown four covers, a grid; a guest
/// reaches one and is shown two, as halves; an account that reaches neither is
/// shown nothing at all, by the status and by the version as by the pixels.
#[tokio::test]
async fn a_playlist_cover_is_composed_from_the_covers_its_reader_is_shown() {
    let (_temp, config, state) = test_app().await;
    let (owner, owner_token) = admin_with_api_token(&state, "cover-owner").await;
    let (guest, guest_token) = admin_with_api_token(&state, "cover-guest").await;
    let (_stranger, stranger_token) = admin_with_api_token(&state, "cover-stranger").await;
    let (shared, open) = seed_titles(
        &state,
        &config,
        owner,
        "cover-shared",
        5_100,
        &["Red One", "Red Two", "Green"],
    )
    .await;
    let (_private, kept) = seed_titles(
        &state,
        &config,
        owner,
        "cover-private",
        5_200,
        &["Blue", "Yellow", "Bare"],
    )
    .await;
    state
        .db
        .add_library_member(
            owner,
            shared,
            guest,
            waveflow_server::storage::database::LibraryRole::Listener,
            now_ms(),
        )
        .await
        .unwrap();
    let red = store_cover(&state, &config, RED).await;
    let green = store_cover(&state, &config, GREEN).await;
    let blue = store_cover(&state, &config, BLUE).await;
    let yellow = store_cover(&state, &config, YELLOW).await;
    for (track, cover) in [
        (open[0], &red),
        (open[1], &red),
        (open[2], &green),
        (kept[0], &blue),
        (kept[1], &yellow),
    ] {
        set_cover(&state, track, cover).await;
    }
    let router = waveflow_server::app(&config, state.clone());

    // Blue, red, red again, yellow, green, and a track with no cover.
    let created = json_body(
        send_json(
            &router,
            "POST",
            "/api/v2/playlists",
            &owner_token,
            Some(serde_json::json!({
                "name": "Covered",
                "track_ids": [kept[0], open[0], open[1], kept[1], open[2], kept[2]]
            })),
        )
        .await,
    )
    .await;
    let id = created["id"]
        .as_str()
        .unwrap_or_else(|| panic!("not created: {created}"))
        .to_owned();
    assert!(
        created["cover_version"].is_string(),
        "a created playlist names its cover: {created}"
    );

    // Private still: its owner's, and nobody else's.
    assert_eq!(
        ask_cover(&router, &id, Some(&guest_token), None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        ask_cover(&router, &id, None, None).await.status(),
        StatusCode::UNAUTHORIZED
    );
    let published = send_json(
        &router,
        "PATCH",
        &format!("/api/v2/playlists/{id}"),
        &owner_token,
        Some(serde_json::json!({ "public": true })),
    )
    .await;
    assert_eq!(published.status(), StatusCode::OK);

    // The owner: four distinct covers in the playlist's order, the second red
    // counted once, so yellow and green make the lower row.
    let (cover, owner_version) = cover_of(&router, &id, &owner_token).await;
    assert_colour(&cover, 160, 100, BLUE);
    assert_colour(&cover, 480, 100, RED);
    assert_colour(&cover, 160, 340, YELLOW);
    assert_colour(&cover, 480, 340, GREEN);
    assert_eq!(versions(&router, &id, &owner_token).await, owner_version);

    // The guest: the shared library's two, side by side, top to bottom. Blue
    // and yellow are nowhere in what it is sent.
    let (cover, guest_version) = cover_of(&router, &id, &guest_token).await;
    for y in [100, 340] {
        assert_colour(&cover, 160, y, RED);
        assert_colour(&cover, 480, y, GREEN);
    }
    assert_eq!(versions(&router, &id, &guest_token).await, guest_version);
    assert_ne!(guest_version, owner_version);

    // The stranger sees the playlist and none of its tracks: no version, and
    // the status a playlist that does not exist answers.
    assert_eq!(
        versions(&router, &id, &stranger_token).await,
        serde_json::Value::Null
    );
    assert_eq!(
        ask_cover(&router, &id, Some(&stranger_token), None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        ask_cover(
            &router,
            &uuid::Uuid::new_v4().to_string(),
            Some(&owner_token),
            None
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );

    // A client that holds this version is told so, and sent no image.
    let held = format!("\"{owner_version}\"");
    let unchanged = ask_cover(&router, &id, Some(&owner_token), Some(&held)).await;
    assert_eq!(unchanged.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(unchanged.headers()["etag"], held.as_str());
    assert!(unchanged
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .is_empty());
    // The guest's validator is not the owner's: the same address, another image.
    let other = format!("\"{guest_version}\"");
    assert_eq!(
        ask_cover(&router, &id, Some(&owner_token), Some(&other))
            .await
            .status(),
        StatusCode::OK
    );

    // The order is the cover: green moved to the head takes the first cell,
    // and the version every payload carries moves with it.
    let moved = send_json(
        &router,
        "POST",
        &format!("/api/v2/playlists/{id}/move"),
        &owner_token,
        Some(serde_json::json!({ "from": 4, "to": 0, "track_id": open[2] })),
    )
    .await;
    assert_eq!(moved.status(), StatusCode::OK);
    let (cover, reordered) = cover_of(&router, &id, &owner_token).await;
    assert_ne!(reordered, owner_version);
    assert_colour(&cover, 160, 100, GREEN);
    assert_colour(&cover, 480, 100, BLUE);
    assert_colour(&cover, 160, 340, RED);
    assert_colour(&cover, 480, 340, YELLOW);
    assert_eq!(versions(&router, &id, &owner_token).await, reordered);
    assert_eq!(
        ask_cover(&router, &id, Some(&owner_token), Some(&held))
            .await
            .status(),
        StatusCode::OK,
        "the cover held is no longer this one"
    );

    // A file that goes takes its cover with it, as it takes its row.
    sqlx::query("UPDATE track SET is_available=0 WHERE id=?")
        .bind(open[2].to_string())
        .execute(state.db.pool())
        .await
        .unwrap();
    let (cover, without) = cover_of(&router, &id, &owner_token).await;
    // Three left: strips, blue then red then yellow.
    assert_colour(&cover, 100, 100, BLUE);
    assert_colour(&cover, 320, 100, RED);
    assert_colour(&cover, 540, 100, YELLOW);
    // The listing counts its covers in SQL of its own, and must have dropped
    // the same one.
    assert_ne!(without, reordered);
    assert_eq!(versions(&router, &id, &owner_token).await, without);

    // A disabled account publishes nothing, its covers included.
    assert_eq!(
        ask_cover(&router, &id, Some(&guest_token), None)
            .await
            .status(),
        StatusCode::OK
    );
    set_disabled(&state, owner, true).await;
    assert_eq!(
        ask_cover(&router, &id, Some(&guest_token), None)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
}

/// The composed image is kept in the media cache under its version and
/// served from there, and one composed while a cover's file could not be read
/// is neither kept nor named: it would otherwise be the cover of that version
/// for as long as the cache held it, and confirmed to whoever held a copy.
#[tokio::test]
async fn a_cover_is_kept_only_when_every_source_is_in_it() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "cover-cache").await;
    let (_library, tracks) = seed_titles(
        &state,
        &config,
        owner,
        "cover-cached",
        5_600,
        &["Red", "Green"],
    )
    .await;
    let red = store_cover(&state, &config, RED).await;
    let green = store_cover(&state, &config, GREEN).await;
    set_cover(&state, tracks[0], &red).await;
    set_cover(&state, tracks[1], &green).await;
    let router = waveflow_server::app(&config, state.clone());
    let created = json_body(
        send_json(
            &router,
            "POST",
            "/api/v2/playlists",
            &token,
            Some(serde_json::json!({ "name": "Kept", "track_ids": [tracks[0], tracks[1]] })),
        )
        .await,
    )
    .await;
    let id = created["id"].as_str().unwrap().to_owned();
    let version = created["cover_version"].as_str().unwrap().to_owned();
    let kept = config
        .transcode_cache_dir
        .join(format!("playlist-cover-{version}.jpg"));

    // Green's file is gone: the cover is red alone, and is nobody's to keep.
    let green_file = config.artwork_dir.join(format!("{green}.png"));
    let aside = config.artwork_dir.join("aside");
    std::fs::rename(&green_file, &aside).unwrap();
    let partial = ask_cover(&router, &id, Some(&token), None).await;
    assert_eq!(partial.status(), StatusCode::OK);
    assert_eq!(partial.headers()["cache-control"], "private, no-store");
    assert!(partial.headers().get("etag").is_none());
    let bytes = partial.into_body().collect().await.unwrap().to_bytes();
    let cover = image::load_from_memory(&bytes).unwrap().to_rgb8();
    assert_colour(&cover, 160, 100, RED);
    assert_colour(&cover, 480, 100, RED);
    assert!(!kept.exists(), "a partial cover was kept");

    // Back, the cover is both, named, and kept as the bytes it was sent as.
    std::fs::rename(&aside, &green_file).unwrap();
    let whole = ask_cover(&router, &id, Some(&token), None).await;
    assert_eq!(whole.headers()["etag"], format!("\"{version}\"").as_str());
    let bytes = whole.into_body().collect().await.unwrap().to_bytes();
    let cover = image::load_from_memory(&bytes).unwrap().to_rgb8();
    assert_colour(&cover, 160, 100, RED);
    assert_colour(&cover, 480, 100, GREEN);
    assert_eq!(std::fs::read(&kept).unwrap(), &bytes[..]);

    // And the cache is what is served: whatever it holds under the version.
    std::fs::write(&kept, b"the cached cover").unwrap();
    let cached = ask_cover(&router, &id, Some(&token), None).await;
    assert_eq!(cached.status(), StatusCode::OK);
    assert_eq!(
        &cached.into_body().collect().await.unwrap().to_bytes()[..],
        b"the cached cover"
    );
}

/// A playlist of more than four covers: the listing reads the first four in
/// SQL of its own, ranked and cut there, and names the cover the opened
/// playlist and the route name — whichever four, in whichever order, the
/// entries show first.
#[tokio::test]
async fn a_listing_names_the_first_four_of_many_covers() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "cover-many").await;
    let (_library, tracks) = seed_titles(
        &state,
        &config,
        owner,
        "cover-many",
        5_700,
        &["One", "Two", "Three", "Four", "Five", "Six"],
    )
    .await;
    let colours = [RED, GREEN, BLUE, YELLOW, PURPLE, [20, 200, 200]];
    let mut covers = Vec::new();
    for (track, colour) in tracks.iter().zip(colours) {
        let cover = store_cover(&state, &config, colour).await;
        set_cover(&state, *track, &cover).await;
        covers.push(cover);
    }
    let router = waveflow_server::app(&config, state.clone());
    // Twice over, in two orders, so the four are not the four lowest hashes
    // nor the four first tracks of the library by chance.
    for order in [[5, 2, 0, 4, 1, 3], [3, 3, 1, 5, 0, 2]] {
        let created = json_body(
            send_json(
                &router,
                "POST",
                "/api/v2/playlists",
                &token,
                Some(serde_json::json!({
                    "name": "Many",
                    "track_ids": order.map(|index| tracks[index])
                })),
            )
            .await,
        )
        .await;
        let id = created["id"].as_str().unwrap().to_owned();
        let mut first_four: Vec<&str> = Vec::new();
        for index in order {
            if first_four.len() < 4 && !first_four.contains(&covers[index].as_str()) {
                first_four.push(&covers[index]);
            }
        }
        let expected =
            waveflow_server::services::playlist_cover_version(first_four.iter().copied()).unwrap();
        assert_eq!(versions(&router, &id, &token).await, expected.as_str());
        let (cover, version) = cover_of(&router, &id, &token).await;
        assert_eq!(version, expected);
        assert_colour(&cover, 160, 100, colours[order[0]]);
    }
}

/// The version names the first four distinct covers, in their order, and
/// nothing past them: it is what two readers shown the same covers share, and
/// what tells a client its copy is no longer the cover.
#[test]
fn a_cover_version_names_the_first_four_distinct_covers() {
    use waveflow_server::services::playlist_cover_version as version;
    assert_eq!(version([]), None);
    let four = version(["a", "b", "c", "d"]).unwrap();
    assert_eq!(four.len(), 64);
    // A cover met again adds nothing, wherever it comes back.
    assert_eq!(version(["a", "a", "b", "c", "b", "d"]).unwrap(), four);
    // Nor does a fifth, or anything after it.
    assert_eq!(version(["a", "b", "c", "d", "e", "f"]).unwrap(), four);
    // The order is the cover, and so is each one of the four.
    assert_ne!(version(["b", "a", "c", "d"]).unwrap(), four);
    assert_ne!(version(["a", "b", "c"]).unwrap(), four);
    assert_ne!(version(["a", "b", "c", "e"]).unwrap(), four);
    // Two covers are not one whose name is both of theirs.
    assert_ne!(version(["ab", "c"]), version(["a", "bc"]));
}

/// A playlist with no entry, and one whose entries carry no cover, have no
/// image and say so in every payload: a client draws its own placeholder
/// without asking.
#[tokio::test]
async fn a_playlist_with_no_cover_to_show_answers_none() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "cover-none").await;
    let (_library, bare) =
        seed_titles(&state, &config, owner, "cover-bare", 5_300, &["Bare"]).await;
    let router = waveflow_server::app(&config, state.clone());
    for tracks in [serde_json::json!([]), serde_json::json!([bare[0]])] {
        let created = json_body(
            send_json(
                &router,
                "POST",
                "/api/v2/playlists",
                &token,
                Some(serde_json::json!({ "name": "Plain", "track_ids": tracks })),
            )
            .await,
        )
        .await;
        let id = created["id"].as_str().unwrap().to_owned();
        assert_eq!(created["cover_version"], serde_json::Value::Null);
        assert_eq!(
            versions(&router, &id, &token).await,
            serde_json::Value::Null
        );
        assert_eq!(
            ask_cover(&router, &id, Some(&token), None).await.status(),
            StatusCode::NOT_FOUND
        );
    }
}

/// A track with no cover of its own is read with the one a MusicBrainz match
/// gave its album (RFC-032 decision 7), in a listing as in the songs: the
/// listing takes the cover through SQL of its own, and must not forget it.
#[tokio::test]
async fn a_listing_and_an_opened_playlist_name_the_same_cover() {
    let (_temp, config, state) = test_app().await;
    let (owner, token) = admin_with_api_token(&state, "cover-fill").await;
    let (library, filled) =
        seed_titles(&state, &config, owner, "cover-filled", 5_400, &["Filled"]).await;
    let (_other, own) = seed_titles(&state, &config, owner, "cover-own", 5_500, &["Own"]).await;
    let purple = store_cover(&state, &config, PURPLE).await;
    let green = store_cover(&state, &config, GREEN).await;
    set_cover(&state, own[0], &green).await;
    let album: String = sqlx::query_scalar("SELECT album_id FROM track WHERE id=?")
        .bind(filled[0].to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO musicbrainz_album_fill \
         (album_id, library_id, artwork_hash, artwork_in_catalog, updated_at) VALUES (?, ?, ?, 1, 1)",
    )
    .bind(&album)
    .bind(library.to_string())
    .bind(&purple)
    .execute(state.db.pool())
    .await
    .unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let created = json_body(
        send_json(
            &router,
            "POST",
            "/api/v2/playlists",
            &token,
            Some(serde_json::json!({ "name": "Filled", "track_ids": [filled[0], own[0]] })),
        )
        .await,
    )
    .await;
    let id = created["id"].as_str().unwrap().to_owned();
    assert_eq!(
        created["songs"][0]["artwork_hash"], purple,
        "the song is read with its album's cover: {created}"
    );

    let (cover, version) = cover_of(&router, &id, &token).await;
    assert_colour(&cover, 160, 100, PURPLE);
    assert_colour(&cover, 480, 100, GREEN);
    assert_eq!(versions(&router, &id, &token).await, version);
}
