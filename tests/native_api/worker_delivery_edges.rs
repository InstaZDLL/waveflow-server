//! What a worker's files must survive beyond their attempt (RFC-033 decision
//! 6): a library deleted or moved under them, a grant narrowed to the job
//! alone, a delivery the worker never declared, a full batch of offers, a
//! previous attempt's leftovers, files that will not go, a grant given
//! back, and a member's expired reservation.

use super::worker_delivery::{flac, staged_one};
use super::worker_jobs::*;
use super::*;

/// A session a previous attempt of `job` left behind, inserted as the row
/// alone, `created_at` deciding where the cleanup meets it.
async fn left_session(fx: &Jobs, job: &str, created_at: i64) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO worker_upload_session \
           (id, job_id, attempt_id, worker_id, declared_hash, declared_size, extension, created_at) \
         VALUES (?, ?, ?, ?, ?, 10, 'flac', ?)",
    )
    .bind(&id)
    .bind(job)
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&fx.worker)
    .bind(blake3::hash(id.as_bytes()).to_hex().to_string())
    .bind(created_at)
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    id
}

#[tokio::test]
async fn a_deleted_library_takes_a_workers_files_with_it() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let id = staged_one(&fx, &job, &attempt, 410).await;
    let file = fx.delivered(&id, "flac");
    assert!(file.exists());
    send_json(
        &fx.router,
        "DELETE",
        &format!("/api/v2/libraries/{}", fx.library),
        &fx.admin_session,
        Some(serde_json::json!({"confirm": "Jobs library"})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    // The rows went with the library: nothing would have found the file again.
    assert_eq!(fx.sessions().await, 0);
    assert!(!file.exists());
}

#[tokio::test]
async fn a_library_root_does_not_move_from_under_a_workers_files() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let id = staged_one(&fx, &job, &attempt, 420).await;
    let elsewhere = fx._dir.path().join("data").join("jobs-elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let path = format!("/api/v2/libraries/{}", fx.library);
    let body = serde_json::json!({"path": elsewhere.to_string_lossy()});
    let repath = || {
        send_json(
            &fx.router,
            "PATCH",
            &path,
            &fx.admin_session,
            Some(body.clone()),
        )
    };
    repath().await.assert_status(StatusCode::CONFLICT).await;
    assert!(fx.delivered(&id, "flac").exists());
    // Once the job lets its files go, the root is the administrator's again.
    fx.decide(&job, "cancel", None)
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.cleared().await;
    assert!(!fx.delivered(&id, "flac").exists());
    repath().await.assert_status(StatusCode::OK).await;
}

#[tokio::test]
async fn withdrawing_delivery_alone_clears_the_files_and_keeps_the_attempt() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let id = staged_one(&fx, &job, &attempt, 430).await;
    // The job kind stays granted: the attempt runs on, its files do not.
    fx.grant(&fx.owner, &["job:acquire.release"])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.cleared().await;
    assert!(!fx.delivered(&id, "flac").exists());
    assert_eq!(fx.job(&job).await["state"], "delivering");
    send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/worker/jobs/{job}/heartbeat"),
        &fx.worker_token,
        Some(serde_json::json!({"attempt_id": attempt, "phase": "delivering"})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    // Granted again, the attempt starts its files over.
    fx.grant(&fx.owner, &["job:acquire.release", "library:deliver"])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.session_state(&id)
        .await
        .assert_status(StatusCode::NOT_FOUND)
        .await;
}

#[tokio::test]
async fn a_worker_delivers_only_what_its_hello_declared() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    // Granted both, declaring the job alone.
    hello(&fx.router, &fx.worker_token, &["job:acquire.release"]).await;
    let (bytes, hash) = flac(fx._dir.path(), 440);
    let refused = fx
        .offer_as(
            &fx.worker_token,
            &job,
            &attempt,
            &[(&hash, bytes.len() as i64, "flac")],
        )
        .await
        .assert_status(StatusCode::FORBIDDEN)
        .await;
    assert_eq!(refused["code"], "worker_delivery_not_granted");
    assert_eq!(fx.sessions().await, 0);
}

#[tokio::test]
async fn a_full_batch_of_offers_fits_in_its_body() {
    let fx = jobs_fixture_with(|config| config.uploads.batch_limit = 200).await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let hashes: Vec<String> = (0..200u32)
        .map(|n| blake3::hash(&n.to_le_bytes()).to_hex().to_string())
        .collect();
    let offers: Vec<(&str, i64, &str)> = hashes
        .iter()
        .map(|hash| (hash.as_str(), 1_000, "flac"))
        .collect();
    // Past the ordinary 16 KiB, within a member's negotiation.
    let verdicts = fx.offer(&job, &attempt, &offers).await;
    assert_eq!(verdicts.len(), 200);
    // Two tracks, two sessions; the rest wait for none.
    let accepted = verdicts
        .iter()
        .filter(|verdict| verdict["decision"] == "accepted")
        .count();
    assert_eq!(accepted, 2);
}

#[tokio::test]
async fn a_previous_attempts_session_does_not_move_the_job_on() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    left_session(&fx, &job, now_ms()).await;
    // This attempt opens nothing: the job is not delivering yet.
    let verdicts = fx
        .offer(&job, &attempt, &[(&"ab".repeat(32), 1000, "txt")])
        .await;
    assert_eq!(verdicts[0]["decision"], "unsupported_format");
    assert_eq!(fx.job(&job).await["state"], "claimed");
}

#[tokio::test]
async fn files_that_will_not_go_do_not_hide_the_others() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, _attempt) = fx.claimed(1).await;
    // A full query of sessions whose files cannot be deleted: a folder sits
    // where each file would be.
    for n in 0..200 {
        let id = left_session(&fx, &job, 1_000 + n).await;
        std::fs::create_dir_all(fx.delivered(&id, "flac").join("held")).unwrap();
    }
    // And after them, one that can.
    let free = left_session(&fx, &job, 5_000).await;
    std::fs::write(fx.delivered(&free, "flac"), b"0123456789").unwrap();
    fx.state.services.sweep_deliveries().await.unwrap();
    assert!(!fx.delivered(&free, "flac").exists());
    assert_eq!(fx.sessions().await, 200);
}

/// `library:deliver` withdrawn closes the worker's sessions in the same
/// transaction: given back before the cleanup could delete them — here, a
/// file that will not go — the grant revives none of them, and the attempt
/// sends the file again from the start.
#[tokio::test]
async fn a_grant_given_back_does_not_revive_its_sessions() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let (bytes, hash) = flac(fx._dir.path(), 450);
    let size = bytes.len() as i64;
    let first = fx.offer(&job, &attempt, &[(&hash, size, "flac")]).await;
    let session = first[0]["session"]["session_id"]
        .as_str()
        .unwrap()
        .to_owned();
    std::fs::create_dir_all(fx.delivered(&session, "flac").join("held")).unwrap();
    for granted in [
        &["job:acquire.release"][..],
        &["job:acquire.release", "library:deliver"][..],
    ] {
        fx.grant(&fx.owner, granted)
            .await
            .assert_status(StatusCode::OK)
            .await;
    }
    fx.session_state(&session)
        .await
        .assert_status(StatusCode::NOT_FOUND)
        .await;
    let again = fx.offer(&job, &attempt, &[(&hash, size, "flac")]).await;
    assert_eq!(again[0]["decision"], "accepted");
    assert_ne!(again[0]["session"]["session_id"], session.as_str());
    // Closed, the old session is the cleanup's as soon as its file will go;
    // the new one is not.
    std::fs::remove_dir_all(fx.delivered(&session, "flac")).unwrap();
    fx.state.services.sweep_deliveries().await.unwrap();
    assert_eq!(fx.sessions().await, 1);
}

/// A member's session past its time reserves nothing: an offer clears it
/// before it counts what the library has left, as a member's negotiation does.
#[tokio::test]
async fn an_expired_members_session_reserves_nothing_for_a_worker() {
    let quota = 1024 * 1024;
    let fx = jobs_fixture_with(|config| config.uploads.library_quota_bytes = quota).await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let member: String = sqlx::query_scalar("SELECT id FROM account ORDER BY created_at LIMIT 1")
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO upload_session \
           (id, library_id, user_id, declared_hash, declared_size, extension, created_at, expires_at) \
         VALUES (?, ?, ?, ?, ?, 'flac', 0, 1)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(fx.library.to_string())
    .bind(&member)
    .bind("cd".repeat(32))
    .bind(quota)
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    let (bytes, hash) = flac(fx._dir.path(), 460);
    let verdicts = fx
        .offer(&job, &attempt, &[(&hash, bytes.len() as i64, "flac")])
        .await;
    assert_eq!(verdicts[0]["decision"], "accepted");
}
