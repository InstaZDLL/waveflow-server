//! Abandoning a blocked publication (RFC-033 decision 6): it takes back the
//! files it moved there, and only those nothing else counts on. Over the
//! fixture of `worker_jobs`.

use super::worker_delivery::staged_one;
use super::worker_jobs::*;
use super::*;

#[tokio::test]
async fn an_abandoned_publication_deletes_its_own_files_and_no_others() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    let moved = fx.final_path(&sessions[0]).await;
    // Other bytes hold the second file's final path.
    let taken = fx.final_path(&sessions[1]).await;
    std::fs::write(&taken, b"not the delivered bytes").unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert_eq!(
        fx.job(&job).await["publication_blocked"],
        "final_path_taken"
    );
    assert!(moved.is_file());

    fx.publication(&job, "abandon", &fx.listener)
        .await
        .assert_status(StatusCode::NOT_FOUND)
        .await;
    let abandoned = fx
        .publication(&job, "abandon", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(abandoned["state"], "failed");
    assert_eq!(abandoned["error_code"], "publication_abandoned");
    assert_eq!(abandoned["error_detail"], "final_path_taken");
    fx.cleared().await;
    assert!(!moved.exists());
    assert!(!fx.delivered(&sessions[1], "flac").exists());
    // What the job did not put there stays.
    assert_eq!(std::fs::read(&taken).unwrap(), b"not the delivered bytes");
    assert_eq!(fx.tracks().await, 0);
    fx.publication(&job, "abandon", &fx.owner)
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
}

#[tokio::test]
async fn abandoning_spares_a_file_another_publication_counts_on() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    // Two jobs deliver the same first file; each stops on its second.
    let mut blocked = Vec::new();
    for (n, second) in [(1, 520), (2, 560)] {
        let (job, attempt) = fx.claimed(n).await;
        let shared = staged_one(&fx, &job, &attempt, 300).await;
        let other = staged_one(&fx, &job, &attempt, second).await;
        std::fs::create_dir_all(fx.final_path(&other).await).unwrap();
        let shared_path = fx.final_path(&shared).await;
        fx.succeed(&job, &attempt, &[(1, &shared), (2, &other)])
            .await
            .assert_status(StatusCode::OK)
            .await;
        fx.publish(false).await;
        assert_eq!(
            fx.job(&job).await["publication_blocked"],
            "final_path_taken"
        );
        blocked.push((job, shared_path));
    }
    // The first moved the shared file into place; the second found it there.
    let (first, shared_path) = &blocked[0];
    assert_eq!(shared_path, &blocked[1].1);
    fx.publication(first, "abandon", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert!(shared_path.is_file());
    // The second, abandoned too, takes it back: it is the last to count on it.
    fx.publication(&blocked[1].0, "abandon", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert!(!shared_path.exists());
}

#[tokio::test]
async fn abandoning_keeps_a_file_replaced_since_the_move() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    let moved = fx.final_path(&sessions[0]).await;
    std::fs::create_dir_all(fx.final_path(&sessions[1]).await).unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert!(moved.is_file());
    // Someone else's bytes at the path the job moved its file to.
    std::fs::write(&moved, b"put there since").unwrap();
    fx.publication(&job, "abandon", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(std::fs::read(&moved).unwrap(), b"put there since");
}

#[tokio::test]
async fn a_members_stuck_upload_leaves_a_publications_file_alone() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    let moved = fx.final_path(&sessions[0]).await;
    std::fs::create_dir_all(fx.final_path(&sessions[1]).await).unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert!(moved.is_file());
    // A member's session for the same bytes, expired, that never got there.
    let hash: String = sqlx::query_scalar(
        "SELECT full_hash FROM worker_publication_file WHERE job_id = ? AND position = 0",
    )
    .bind(&job)
    .fetch_one(fx.state.db.pool())
    .await
    .unwrap();
    let member: String = sqlx::query_scalar(
        "SELECT user_id FROM library_member WHERE library_id = ? AND role = 'owner'",
    )
    .bind(fx.library.to_string())
    .fetch_one(fx.state.db.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO upload_session \
           (id, library_id, user_id, declared_hash, declared_size, extension, created_at, expires_at) \
         VALUES (?, ?, ?, ?, 1, 'flac', 1, 1)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(fx.library.to_string())
    .bind(&member)
    .bind(&hash)
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    // The next negotiation sweeps it first.
    send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/libraries/{}/uploads", fx.library),
        &fx.owner,
        Some(serde_json::json!({ "offers": [{
            "full_hash": format!("{:064x}", 7),
            "size_bytes": 4096,
            "extension": "flac",
        }] })),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM upload_session WHERE expires_at = 1")
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap();
    assert_eq!(left, 0, "the sweep ran");
    assert!(moved.is_file());
    // Another member's session for those bytes, expired: the sweep's to
    // clean, not a reason for the abandonment to keep the file.
    sqlx::query(
        "INSERT INTO upload_session \
           (id, library_id, user_id, declared_hash, declared_size, extension, created_at, expires_at) \
         VALUES (?, ?, ?, ?, 1, 'flac', 1, 1)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(fx.library.to_string())
    .bind(&member)
    .bind(&hash)
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    fx.publication(&job, "abandon", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert!(!moved.exists());
}

#[tokio::test]
async fn abandoning_spares_a_file_an_expired_session_is_still_committing() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    let moved = fx.final_path(&sessions[0]).await;
    std::fs::create_dir_all(fx.final_path(&sessions[1]).await).unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    let hash: String = sqlx::query_scalar(
        "SELECT full_hash FROM worker_publication_file WHERE job_id = ? AND position = 0",
    )
    .bind(&job)
    .fetch_one(fx.state.db.pool())
    .await
    .unwrap();
    let member: String = sqlx::query_scalar(
        "SELECT user_id FROM library_member WHERE library_id = ? AND role = 'owner'",
    )
    .bind(fx.library.to_string())
    .fetch_one(fx.state.db.pool())
    .await
    .unwrap();
    // A member's session for those bytes, expired while its commit, which
    // read it in time, still holds its lock.
    let session = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO upload_session \
           (id, library_id, user_id, declared_hash, declared_size, extension, created_at, expires_at) \
         VALUES (?, ?, ?, ?, 1, 'flac', 1, 1)",
    )
    .bind(session.to_string())
    .bind(fx.library.to_string())
    .bind(&member)
    .bind(&hash)
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    let lock = fx.state.services.upload_session_lock(session);
    let _committing = lock.lock().await;
    fx.publication(&job, "abandon", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert!(moved.is_file());
}

#[tokio::test]
async fn a_members_stuck_file_a_publication_found_is_handed_to_it() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    let found = fx.final_path(&sessions[0]).await;
    // A member's commit left these very bytes under the final name, and its
    // session expired.
    std::fs::copy(fx.delivered(&sessions[0], "flac"), &found).unwrap();
    let hash: String =
        sqlx::query_scalar("SELECT declared_hash FROM worker_upload_session WHERE id = ?")
            .bind(&sessions[0])
            .fetch_one(fx.state.db.pool())
            .await
            .unwrap();
    let member: String = sqlx::query_scalar(
        "SELECT user_id FROM library_member WHERE library_id = ? AND role = 'owner'",
    )
    .bind(fx.library.to_string())
    .fetch_one(fx.state.db.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO upload_session \
           (id, library_id, user_id, declared_hash, declared_size, extension, created_at, expires_at) \
         VALUES (?, ?, ?, ?, 1, 'flac', 1, 1)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(fx.library.to_string())
    .bind(&member)
    .bind(&hash)
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    // The publication finds the same bytes in place, then stops on its second.
    std::fs::create_dir_all(fx.final_path(&sessions[1]).await).unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert_eq!(
        fx.job(&job).await["publication_blocked"],
        "final_path_taken"
    );
    // The sweep spares the file for the publication, and drops the session.
    send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/libraries/{}/uploads", fx.library),
        &fx.owner,
        Some(serde_json::json!({ "offers": [{
            "full_hash": format!("{:064x}", 7),
            "size_bytes": 4096,
            "extension": "flac",
        }] })),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert!(found.is_file());
    // Abandoned, the publication takes it back: nobody else is left to.
    fx.publication(&job, "abandon", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert!(!found.exists());
}

/// The sweep spares a file for a publication and drops the session that held
/// it as one write. Were the hand-over written first and the row dropped in a
/// later hold of the gate, an abandonment could run between the two: it reads
/// the session's lock, which the sweep holds, as a commit that may have just
/// moved the file there, leaves the file, and the sweep then drops the only
/// row left that remembers it. A row that will not go shows the two are one.
#[tokio::test]
async fn the_sweep_hands_a_file_over_only_with_the_session_it_drops() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    let found = fx.final_path(&sessions[0]).await;
    std::fs::copy(fx.delivered(&sessions[0], "flac"), &found).unwrap();
    let hash: String =
        sqlx::query_scalar("SELECT declared_hash FROM worker_upload_session WHERE id = ?")
            .bind(&sessions[0])
            .fetch_one(fx.state.db.pool())
            .await
            .unwrap();
    let member: String = sqlx::query_scalar(
        "SELECT user_id FROM library_member WHERE library_id = ? AND role = 'owner'",
    )
    .bind(fx.library.to_string())
    .fetch_one(fx.state.db.pool())
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO upload_session \
           (id, library_id, user_id, declared_hash, declared_size, extension, created_at, expires_at) \
         VALUES (?, ?, ?, ?, 1, 'flac', 1, 1)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(fx.library.to_string())
    .bind(&member)
    .bind(&hash)
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    std::fs::create_dir_all(fx.final_path(&sessions[1]).await).unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    let counted_on = || async {
        sqlx::query_scalar::<_, i64>(
            "SELECT renamed FROM worker_publication_file WHERE job_id = ? AND session_id = ?",
        )
        .bind(&job)
        .bind(&sessions[0])
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap()
    };
    assert_eq!(counted_on().await, 0, "found in place, not moved there");
    // A negotiation sweeps first.
    let uploads = format!("/api/v2/libraries/{}/uploads", fx.library);
    let sweep = || {
        send_json(
            &fx.router,
            "POST",
            &uploads,
            &fx.owner,
            Some(serde_json::json!({ "offers": [{
                "full_hash": format!("{:064x}", 7),
                "size_bytes": 4096,
                "extension": "flac",
            }] })),
        )
    };
    sqlx::query(
        "CREATE TRIGGER kept BEFORE DELETE ON upload_session \
         BEGIN SELECT RAISE(ABORT, 'kept'); END",
    )
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    assert_ne!(sweep().await.status(), StatusCode::OK);
    let sessions_left = || async {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM upload_session WHERE expires_at = 1")
            .fetch_one(fx.state.db.pool())
            .await
            .unwrap()
    };
    assert_eq!(sessions_left().await, 1);
    assert_eq!(
        counted_on().await,
        0,
        "the session still holds the file: nothing was handed over"
    );
    assert!(found.is_file());
    sqlx::query("DROP TRIGGER kept")
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    sweep().await.assert_status(StatusCode::OK).await;
    assert_eq!(sessions_left().await, 0);
    assert_eq!(counted_on().await, 1, "the publication's to take back now");
    assert!(found.is_file());
}

#[tokio::test]
async fn a_members_failed_commit_leaves_a_file_a_publication_counts_on() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    std::fs::create_dir_all(fx.final_path(&sessions[1]).await).unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert_eq!(
        fx.job(&job).await["publication_blocked"],
        "final_path_taken"
    );
    // A member sends bytes the catalogue cannot read, under the very name a
    // file of that publication has: its read fails where the worker's did
    // not, as a disk can make it.
    let bytes = b"MZ this is not audio, whatever it is called".to_vec();
    let hash = blake3::hash(&bytes).to_hex().to_string();
    let relative = format!(".waveflow-managed/{hash}.flac");
    sqlx::query(
        "UPDATE worker_publication_file SET relative_path = ?, full_hash = ?, renamed = 0 \
         WHERE job_id = ? AND session_id = ?",
    )
    .bind(&relative)
    .bind(&hash)
    .bind(&job)
    .bind(&sessions[0])
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    let offered = send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/libraries/{}/uploads", fx.library),
        &fx.owner,
        Some(serde_json::json!({ "offers": [{
            "full_hash": hash,
            "size_bytes": bytes.len(),
            "extension": "flac",
        }] })),
    )
    .await;
    let session = json_body(offered).await["verdicts"][0]["session"]["session_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let member = |request: axum::http::request::Builder, body: Body| {
        let router = fx.router.clone();
        let request = request
            .header("authorization", format!("Bearer {}", fx.owner))
            .header("content-type", "application/octet-stream")
            .body(body)
            .unwrap();
        async move { router.oneshot(request).await.unwrap().status() }
    };
    assert_eq!(
        member(
            Request::put(format!("/api/v2/uploads/{session}/chunks/0")),
            Body::from(bytes)
        )
        .await,
        StatusCode::OK
    );
    assert_eq!(
        member(
            Request::post(format!("/api/v2/uploads/{session}/commit")),
            Body::empty()
        )
        .await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    // The file stays for the publication, which now has it to take back.
    assert!(fx.library_root().join(&relative).is_file());
    let renamed: i64 = sqlx::query_scalar(
        "SELECT renamed FROM worker_publication_file WHERE job_id = ? AND session_id = ?",
    )
    .bind(&job)
    .bind(&sessions[0])
    .fetch_one(fx.state.db.pool())
    .await
    .unwrap();
    assert_eq!(renamed, 1);
}

#[tokio::test]
async fn abandoning_takes_back_a_file_a_session_for_another_name_does_not_hold() {
    // A member's session for the same bytes, live or still committing, holds
    // the publication's file under its own extension. Under another one it
    // leads to another final name, and holds nothing of this publication's.
    for (extension, expires_in, stays) in [
        ("flac", 3_600_000, true),
        ("flac", -3_600_000, true),
        ("mp3", 3_600_000, false),
        ("mp3", -3_600_000, false),
    ] {
        let fx = jobs_fixture().await;
        fx.open_for_delivery().await;
        let (job, attempt, sessions) = fx.staged(1, 2).await;
        let moved = fx.final_path(&sessions[0]).await;
        std::fs::create_dir_all(fx.final_path(&sessions[1]).await).unwrap();
        fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
            .await
            .assert_status(StatusCode::OK)
            .await;
        fx.publish(false).await;
        assert!(moved.is_file());
        let hash: String = sqlx::query_scalar(
            "SELECT full_hash FROM worker_publication_file WHERE job_id = ? AND position = 0",
        )
        .bind(&job)
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap();
        let member: String = sqlx::query_scalar(
            "SELECT user_id FROM library_member WHERE library_id = ? AND role = 'owner'",
        )
        .bind(fx.library.to_string())
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap();
        let session = uuid::Uuid::new_v4();
        sqlx::query(
            "INSERT INTO upload_session \
               (id, library_id, user_id, declared_hash, declared_size, extension, \
                created_at, expires_at) \
             VALUES (?, ?, ?, ?, 1, ?, 1, ?)",
        )
        .bind(session.to_string())
        .bind(fx.library.to_string())
        .bind(&member)
        .bind(&hash)
        .bind(extension)
        .bind(now_ms() + expires_in)
        .execute(fx.state.db.pool())
        .await
        .unwrap();
        let lock = fx.state.services.upload_session_lock(session);
        let _committing = lock.lock().await;

        fx.publication(&job, "abandon", &fx.owner)
            .await
            .assert_status(StatusCode::OK)
            .await;
        assert_eq!(
            moved.is_file(),
            stays,
            "a {extension} session expiring in {expires_in} ms"
        );
    }
}

#[tokio::test]
async fn an_abandonment_outlives_the_request_that_asked_for_it() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    let moved = fx.final_path(&sessions[0]).await;
    std::fs::create_dir_all(fx.final_path(&sessions[1]).await).unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert!(moved.is_file());
    let owner: String = sqlx::query_scalar(
        "SELECT user_id FROM library_member WHERE library_id = ? AND role = 'owner'",
    )
    .bind(fx.library.to_string())
    .fetch_one(fx.state.db.pool())
    .await
    .unwrap();
    let abandon = || {
        fx.state.services.abandon_publication(
            owner.parse().unwrap(),
            fx.library,
            job.parse().unwrap(),
        )
    };
    // Another writer holds the database, so the abandonment waits before it
    // deletes anything.
    let mut writer = fx.state.db.pool().acquire().await.unwrap();
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut *writer)
        .await
        .unwrap();
    // The request is dropped once the abandonment has started, as one that
    // timed out is.
    {
        let mut asked = std::pin::pin!(abandon());
        loop {
            assert!(futures_util::poll!(asked.as_mut()).is_pending());
            // Set going and not yet run: this task has not yielded since.
            if fx.state.services.abandonments_under_way() > 0 {
                break;
            }
            tokio::task::yield_now().await;
        }
    }
    // Asked again while it runs: a conflict, not the same reads queued again.
    let again = tokio::time::timeout(std::time::Duration::from_secs(2), abandon()).await;
    assert!(matches!(again, Ok(Err(ServiceError::Conflict))));
    assert_eq!(fx.job(&job).await["state"], "publishing");
    assert!(moved.is_file());
    sqlx::query("ROLLBACK").execute(&mut *writer).await.unwrap();
    drop(writer);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while fx.job(&job).await["state"] != "failed" {
        assert!(
            std::time::Instant::now() < deadline,
            "the abandonment ended"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(!moved.exists());
}
