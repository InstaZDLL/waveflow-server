//! A commit called again, and a commit whose caller went away.
//!
//! A commit moves the file to its final name before it reads it and writes
//! its track. A step that fails after that keeps the session, the only thing
//! that remembers the file; the commit that follows must go on from the file
//! where it stands, never read the missing staging file as a transfer with
//! nothing left.

use super::*;

/// A session whose every byte arrived, with the names its file goes by:
/// (session, staging, final).
async fn received(
    config: &waveflow_server::Config,
    state: &waveflow_server::AppState,
    fixture: &Fixture,
    bytes: &[u8],
    extension: &str,
) -> (String, std::path::PathBuf, std::path::PathBuf) {
    let session = open_session(config, state, fixture, bytes, extension).await;
    let (sent, _) = put_chunk(config, state, &fixture.token, &session, 0, bytes).await;
    assert_eq!(sent, StatusCode::OK);
    let managed = state
        .db
        .library_for_user(fixture.owner, fixture.library)
        .await
        .unwrap()
        .unwrap()
        .root_path
        .join(".waveflow-managed");
    let staging = managed.join(format!("{session}.part"));
    let placed = managed.join(format!("{}.{extension}", blake3_of(bytes)));
    assert!(staging.is_file());
    (session, staging, placed)
}

async fn session_rows(state: &waveflow_server::AppState, session: &str) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM upload_session WHERE id=?")
        .bind(session)
        .fetch_one(state.db.pool())
        .await
        .unwrap()
}

async fn tracks(state: &waveflow_server::AppState, fixture: &Fixture) -> usize {
    state
        .db
        .list_tracks_for_user(fixture.owner, fixture.library)
        .await
        .unwrap()
        .len()
}

/// The track's transaction is refused after the rename: a lock, a full disk,
/// a pool that timed out. The file is under its final name and the session
/// kept. Called again, the commit goes on from that file, as often as it
/// takes, and makes the track once the cause has passed.
#[tokio::test]
async fn a_commit_refused_after_its_rename_succeeds_when_called_again() {
    let (_temp, config, state) = upload_app(|limits| limits.chunk_bytes = 1 << 20).await;
    let (fixture, bytes) = ready_to_send(&config, &state, "refused-track").await;
    let (session, staging, placed) = received(&config, &state, &fixture, &bytes, "wav").await;
    sqlx::query(
        "CREATE TRIGGER refuse_track BEFORE INSERT ON track \
         BEGIN SELECT RAISE(ABORT, 'no track today'); END",
    )
    .execute(state.db.pool())
    .await
    .unwrap();

    // The first commit, then the same one called again while the cause
    // lasts: each leaves the file in place and the row that remembers it.
    for attempt in ["first", "second"] {
        let (status, _) = commit(&config, &state, &fixture.token, &session).await;
        assert!(status.is_server_error(), "{attempt}: {status}");
        assert!(
            placed.is_file(),
            "{attempt}: the file is under its final name"
        );
        assert!(!staging.exists(), "{attempt}");
        assert_eq!(
            session_rows(&state, &session).await,
            1,
            "{attempt}: a file under its final name keeps the session that remembers it"
        );
        assert_eq!(tracks(&state, &fixture).await, 0, "{attempt}");
    }

    sqlx::query("DROP TRIGGER refuse_track")
        .execute(state.db.pool())
        .await
        .unwrap();
    let (status, body) = commit(&config, &state, &fixture.token, &session).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["full_hash"], blake3_of(&bytes));
    assert_eq!(tracks(&state, &fixture).await, 1);
    assert_eq!(session_rows(&state, &session).await, 0);
    assert!(placed.is_file());
}

/// A file the catalogue cannot read, left under its final name by a commit
/// that could neither move it back nor remove it. No scan will ever take it,
/// so a commit called again must not leave it there with no session: it reads
/// it again, and this time takes it back.
#[tokio::test]
async fn a_commit_called_again_takes_back_a_file_the_catalogue_cannot_read() {
    let (_temp, config, state) = upload_app(|limits| limits.chunk_bytes = 4096).await;
    let fixture = fixture(&config, &state, "stuck-unreadable").await;
    state
        .db
        .set_library_accepts_uploads(fixture.owner, fixture.library, true, now_ms())
        .await
        .unwrap();
    let bytes = b"MZ this is not audio, whatever it is called".to_vec();
    let (session, staging, placed) = received(&config, &state, &fixture, &bytes, "flac").await;
    // What that commit left: the file under its final name, and the session.
    std::fs::rename(&staging, &placed).unwrap();

    let (status, _) = commit(&config, &state, &fixture.token, &session).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        !placed.exists() && !staging.exists(),
        "the file went with the session that remembered it"
    );
    assert_eq!(session_rows(&state, &session).await, 0);
    assert_eq!(tracks(&state, &fixture).await, 0);
}

/// The hash is recomputed on a resumed commit too. A file under the final
/// name that is not the bytes declared is not one this session's commit put
/// there: the commit touches neither it nor the session, and the sweep
/// reaches the name through the session, under its guards.
#[tokio::test]
async fn a_commit_called_again_leaves_a_file_it_did_not_declare_to_the_sweep() {
    let (_temp, config, state) = upload_app(|limits| limits.chunk_bytes = 1 << 20).await;
    let (fixture, bytes) = ready_to_send(&config, &state, "not-declared").await;
    let (session, staging, placed) = received(&config, &state, &fixture, &bytes, "wav").await;
    std::fs::remove_file(&staging).unwrap();
    // As long as the file declared, so that its length says nothing: one
    // sample differs, past the header.
    let mut other = bytes.clone();
    *other.last_mut().unwrap() ^= 0xff;
    assert_ne!(blake3_of(&other), blake3_of(&bytes));
    std::fs::write(&placed, &other).unwrap();

    let (status, _) = commit(&config, &state, &fixture.token, &session).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(std::fs::read(&placed).unwrap(), other);
    assert_eq!(session_rows(&state, &session).await, 1);
    assert_eq!(tracks(&state, &fixture).await, 0);

    // Expired, the session lets go of the name: no track and no other
    // session holds it.
    sqlx::query("UPDATE upload_session SET expires_at=1")
        .execute(state.db.pool())
        .await
        .unwrap();
    let (status, _) = negotiate(&config, &state, &fixture, vec![offer(557, 4096, "flac")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(session_rows(&state, &session).await, 0);
    // The file is left to the pass, which reads it: not the bytes its name
    // says, so not a file the server put there, and it stays (RFC-036
    // decision 8). The sweep used to remove whatever stood under the name.
    state.services.remove_recorded_files_now().await;
    assert_eq!(std::fs::read(&placed).unwrap(), other);
    let records: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM managed_file_removal")
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(records, 0);
}

/// A file under neither name leaves nothing to remember: the session goes,
/// as it did before a commit could resume.
#[tokio::test]
async fn a_commit_with_no_file_under_either_name_drops_its_session() {
    let (_temp, config, state) = upload_app(|limits| limits.chunk_bytes = 1 << 20).await;
    let (fixture, bytes) = ready_to_send(&config, &state, "nowhere").await;
    let (session, staging, placed) = received(&config, &state, &fixture, &bytes, "wav").await;
    std::fs::remove_file(&staging).unwrap();

    let (status, _) = commit(&config, &state, &fixture.token, &session).await;

    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(!placed.exists());
    assert_eq!(session_rows(&state, &session).await, 0);
}

/// A commit is a request, and one that times out is dropped where it stands.
/// Dropped between its rename and its track, it would leave the file under
/// its final name with a session and no track until somebody called again.
/// Here the commit is made to wait before it writes, and the request goes
/// away meanwhile: the track is made all the same.
#[tokio::test]
async fn a_commit_outlives_the_request_that_asked_for_it() {
    let (_temp, config, state) = upload_app(|limits| limits.chunk_bytes = 1 << 20).await;
    let (fixture, bytes) = ready_to_send(&config, &state, "outlived-commit").await;
    let (session, _staging, placed) = received(&config, &state, &fixture, &bytes, "wav").await;
    // Another writer holds the database, so the commit waits before its
    // track.
    let mut writer = state.db.pool().acquire().await.unwrap();
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut *writer)
        .await
        .unwrap();
    // Dropped once the file is under its final name, as a request that timed
    // out there is.
    {
        let mut asked = std::pin::pin!(commit(&config, &state, &fixture.token, &session));
        while !placed.exists() {
            assert!(futures_util::poll!(asked.as_mut()).is_pending());
            tokio::task::yield_now().await;
        }
    }
    sqlx::query("ROLLBACK").execute(&mut *writer).await.unwrap();
    drop(writer);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while tracks(&state, &fixture).await == 0 {
        assert!(
            std::time::Instant::now() < deadline,
            "the commit went on without the request that asked for it"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(session_rows(&state, &session).await, 0);
    assert!(placed.is_file());
}

/// A file that cannot be read is not taken back while another member's
/// session leads to its name: the commit that gives it up drops its own
/// session and leaves the file to the other one. That session is then the
/// only thing that remembers the file, and must not drop itself on bytes of
/// its own that were not the ones declared: it stays, and takes the file with
/// it when it expires.
#[tokio::test]
async fn a_file_left_to_another_session_is_not_orphaned_by_that_session() {
    let (_temp, config, state) = upload_app(|limits| limits.chunk_bytes = 4096).await;
    let first = fixture(&config, &state, "left-behind").await;
    state
        .db
        .set_library_accepts_uploads(first.owner, first.library, true, now_ms())
        .await
        .unwrap();
    let bytes = b"MZ this is not audio, whatever it is called".to_vec();
    let (session, _staging, placed) = received(&config, &state, &first, &bytes, "flac").await;

    // Another member declares the same hash, and sends other bytes.
    let (other, other_token) = admin_with_api_token(&state, "second-member").await;
    sqlx::query(
        "INSERT INTO library_member (library_id, user_id, role, created_at) \
         VALUES (?, ?, 'manager', 1)",
    )
    .bind(first.library.to_string())
    .bind(other.to_string())
    .execute(state.db.pool())
    .await
    .unwrap();
    let second = Fixture {
        owner: other,
        library: first.library,
        token: other_token,
    };
    let wrong = vec![b'x'; bytes.len()];
    let (status, body) = negotiate(
        &config,
        &state,
        &second,
        vec![serde_json::json!({
            "full_hash": blake3_of(&bytes),
            "size_bytes": wrong.len(),
            "extension": "flac",
        })],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let other_session = body["verdicts"][0]["session"]["session_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (sent, _) = put_chunk(&config, &state, &second.token, &other_session, 0, &wrong).await;
    assert_eq!(sent, StatusCode::OK);

    // The first commit gives the file up to the other session.
    let (status, _) = commit(&config, &state, &first.token, &session).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(placed.is_file());
    assert_eq!(session_rows(&state, &session).await, 0);

    // Whose own bytes are refused, and whose row stays for the file.
    let (status, _) = commit(&config, &state, &second.token, &other_session).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(placed.is_file());
    assert_eq!(
        session_rows(&state, &other_session).await,
        1,
        "the last session that leads to a file's name remembers it"
    );
    // Kept as a session that has received nothing: called again, its commit
    // does not take the file for its own.
    let (status, _) = commit(&config, &state, &second.token, &other_session).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(placed.is_file());
    assert_eq!(session_rows(&state, &other_session).await, 1);

    sqlx::query("UPDATE upload_session SET expires_at=1")
        .execute(state.db.pool())
        .await
        .unwrap();
    let (status, _) = negotiate(&config, &state, &first, vec![offer(558, 4096, "wav")]).await;
    assert_eq!(status, StatusCode::OK);
    // Through a record, which the pass takes up outside the gate.
    state.services.remove_recorded_files_now().await;
    assert!(!placed.exists(), "and takes it along when it expires");
    assert_eq!(session_rows(&state, &other_session).await, 0);
}

/// The session that drops itself looks at its final name in the hold of the
/// writer gate that drops its row. Looked at before, the name can be free,
/// another member's commit can then leave its unreadable file there for this
/// session, and the row would go on an answer that was no longer true.
///
/// Here a write holds the gate while the commit gives its bytes up, and a
/// file arrives under the final name meanwhile, as that other commit would
/// put it: the row must stay.
#[tokio::test]
async fn a_session_looks_at_its_final_name_in_the_hold_that_drops_it() {
    let (_temp, config, state) = upload_app(|limits| limits.chunk_bytes = 4096).await;
    let (fixture, bytes) = ready_to_send(&config, &state, "late-file").await;
    // Bytes that are not the ones declared: the commit will give them up.
    let wrong = vec![b'x'; bytes.len()];
    let (status, body) = negotiate(
        &config,
        &state,
        &fixture,
        vec![serde_json::json!({
            "full_hash": blake3_of(&bytes),
            "size_bytes": wrong.len(),
            "extension": "wav",
        })],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session = body["verdicts"][0]["session"]["session_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (sent, _) = put_chunk(&config, &state, &fixture.token, &session, 0, &wrong).await;
    assert_eq!(sent, StatusCode::OK);
    let managed = state
        .db
        .library_for_user(fixture.owner, fixture.library)
        .await
        .unwrap()
        .unwrap()
        .root_path
        .join(".waveflow-managed");
    let staging = managed.join(format!("{session}.part"));
    let placed = managed.join(format!("{}.wav", blake3_of(&bytes)));

    // A write that holds the gate: it has it, and waits for the database a
    // foreign transaction holds.
    let mut foreign = state.db.pool().acquire().await.unwrap();
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut *foreign)
        .await
        .unwrap();
    let gate = tokio::spawn({
        let (db, owner, library) = (state.db.clone(), fixture.owner, fixture.library);
        async move {
            db.set_library_accepts_uploads(owner, library, true, now_ms())
                .await
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!gate.is_finished());

    let committing = tokio::spawn({
        let (config, state, token, session) = (
            config.clone(),
            state.clone(),
            fixture.token.clone(),
            session.clone(),
        );
        async move { commit(&config, &state, &token, &session).await.0 }
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while staging.exists() {
        assert!(std::time::Instant::now() < deadline);
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    // Time for a look made before the gate to have been made.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    std::fs::write(&placed, &bytes).unwrap();
    sqlx::query("ROLLBACK")
        .execute(&mut *foreign)
        .await
        .unwrap();
    drop(foreign);
    gate.await.unwrap().unwrap();

    assert_eq!(committing.await.unwrap(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(placed.is_file());
    assert_eq!(
        session_rows(&state, &session).await,
        1,
        "a file that arrived before the row was dropped keeps the row"
    );
}

/// One commit is at work on a session at most. A commit that finds another
/// one at work waits for the session's lock in its own request, and goes
/// away with it: nothing is left to run the commit again once the lock is
/// free, long after the caller that asked for it.
#[tokio::test]
async fn a_commit_waiting_for_its_session_goes_away_with_its_request() {
    let (_temp, config, state) = upload_app(|limits| limits.chunk_bytes = 1 << 20).await;
    let (fixture, bytes) = ready_to_send(&config, &state, "waiting-commit").await;
    let (session, staging, placed) = received(&config, &state, &fixture, &bytes, "wav").await;
    // Held as a commit in progress holds it.
    let lock = state.services.upload_session_lock(session.parse().unwrap());
    let held = lock.lock().await;
    {
        let mut asked = std::pin::pin!(commit(&config, &state, &fixture.token, &session));
        for _ in 0..50 {
            assert!(futures_util::poll!(asked.as_mut()).is_pending());
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    }
    drop(held);
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(
        staging.is_file() && !placed.exists(),
        "the commit whose request went away while it waited did not run"
    );
    assert_eq!(tracks(&state, &fixture).await, 0);
    assert_eq!(session_rows(&state, &session).await, 1);

    // And the session is as it was: a commit asked for again makes the track.
    let (status, _) = commit(&config, &state, &fixture.token, &session).await;
    assert_eq!(status, StatusCode::CREATED);
}

/// A session whose bytes were refused does not make a track of a file
/// somebody else put under its final name: a worker's publication moves its
/// file there before its manifest is done with it, and another member's
/// commit before its track. The session is kept for the name and emptied,
/// so its commit called again resumes on nothing; sent again, its fragments
/// start from the first, and the right bytes make the track.
#[tokio::test]
async fn a_session_whose_bytes_were_refused_does_not_resume_on_another_file() {
    let (_temp, config, state) = upload_app(|limits| limits.chunk_bytes = 4096).await;
    let (fixture, bytes) = ready_to_send(&config, &state, "refused-then-resumed").await;
    let wrong = vec![b'x'; bytes.len()];
    let session = open_session(&config, &state, &fixture, &bytes, "wav").await;
    let (sent, _) = put_chunk(&config, &state, &fixture.token, &session, 0, &wrong).await;
    assert_eq!(sent, StatusCode::OK);
    let placed = state
        .db
        .library_for_user(fixture.owner, fixture.library)
        .await
        .unwrap()
        .unwrap()
        .root_path
        .join(".waveflow-managed")
        .join(format!("{}.wav", blake3_of(&bytes)));
    // The bytes declared, readable, of the size declared, put there by
    // somebody else.
    std::fs::write(&placed, &bytes).unwrap();

    for attempt in ["refused", "called again"] {
        let (status, _) = commit(&config, &state, &fixture.token, &session).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{attempt}");
        assert_eq!(tracks(&state, &fixture).await, 0, "{attempt}");
        assert_eq!(session_rows(&state, &session).await, 1, "{attempt}");
        assert_eq!(std::fs::read(&placed).unwrap(), bytes, "{attempt}");
    }

    let (sent, body) = put_chunk(&config, &state, &fixture.token, &session, 0, &bytes).await;
    assert_eq!(sent, StatusCode::OK, "{body}");
    let (status, _) = commit(&config, &state, &fixture.token, &session).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(tracks(&state, &fixture).await, 1);
}

/// A file under the final name that is not as long as what the session
/// received is not the one its commit renamed, whatever stands there: the
/// commit does not resume on it, and the session's reservation is not
/// settled against a file of another size.
#[tokio::test]
async fn a_commit_does_not_resume_on_a_file_of_another_size() {
    let (_temp, config, state) = upload_app(|limits| limits.chunk_bytes = 4096).await;
    let (fixture, bytes) = ready_to_send(&config, &state, "another-size").await;
    // The hash of one file, declared with another length, and that many
    // bytes sent.
    let sent_bytes = vec![b'x'; bytes.len() + 7];
    let (status, body) = negotiate(
        &config,
        &state,
        &fixture,
        vec![serde_json::json!({
            "full_hash": blake3_of(&bytes),
            "size_bytes": sent_bytes.len(),
            "extension": "wav",
        })],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session = body["verdicts"][0]["session"]["session_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (sent, _) = put_chunk(&config, &state, &fixture.token, &session, 0, &sent_bytes).await;
    assert_eq!(sent, StatusCode::OK);
    let managed = state
        .db
        .library_for_user(fixture.owner, fixture.library)
        .await
        .unwrap()
        .unwrap()
        .root_path
        .join(".waveflow-managed");
    // A complete session with no staging file, and the real file under the
    // name its hash leads to.
    std::fs::remove_file(managed.join(format!("{session}.part"))).unwrap();
    let placed = managed.join(format!("{}.wav", blake3_of(&bytes)));
    std::fs::write(&placed, &bytes).unwrap();

    let (status, _) = commit(&config, &state, &fixture.token, &session).await;

    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(tracks(&state, &fixture).await, 0);
    assert_eq!(session_rows(&state, &session).await, 1);
    assert!(placed.is_file());
}
