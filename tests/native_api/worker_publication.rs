//! Publishing what a worker delivered (RFC-033 decision 6, second half): the
//! manifest a `succeeded` report carries, the point of decision that accepts
//! it, the publication of the job's files together, and a publication that
//! stops. Over the fixtures of `worker_jobs` and `worker_delivery`.

use super::worker_catalogue::{release_json, track, Reply};
use super::worker_delivery::{flac, staged_one};
use super::worker_jobs::*;
use super::*;

impl Jobs {
    /// Sets release `n` to an edition of group `n` with `tracks` tracks.
    pub(super) fn edition_of(&self, n: u128, tracks: u128) {
        let listed: Vec<_> = (1..=tracks)
            .map(|t| {
                (
                    track(t),
                    uuid::Uuid::from_u128(0x3000 + t),
                    format!("Track {t}"),
                )
            })
            .collect();
        self.catalogue.set(
            release(n),
            Reply::Release(release_json(release(n), group(n), &listed)),
        );
    }

    pub(super) async fn report_raw(
        &self,
        job: &str,
        body: serde_json::Value,
    ) -> axum::response::Response {
        send_json(
            &self.router,
            "POST",
            &format!("/api/v2/worker/jobs/{job}/report"),
            &self.worker_token,
            Some(body),
        )
        .await
    }

    /// Reports `succeeded` with a manifest of (track, session) pairs.
    pub(super) async fn succeed(
        &self,
        job: &str,
        attempt: &str,
        files: &[(u128, &str)],
    ) -> axum::response::Response {
        let manifest: Vec<_> = files
            .iter()
            .map(|(t, session)| serde_json::json!({"track_mbid": track(*t), "session_id": session}))
            .collect();
        self.report_raw(
            job,
            serde_json::json!({"attempt_id": attempt, "outcome": "succeeded", "manifest": manifest}),
        )
        .await
    }

    /// Where a staged session's file goes once published.
    pub(super) async fn final_path(&self, session: &str) -> std::path::PathBuf {
        let hash: String =
            sqlx::query_scalar("SELECT declared_hash FROM worker_upload_session WHERE id = ?")
                .bind(session)
                .fetch_one(self.state.db.pool())
                .await
                .unwrap();
        self.library_root()
            .join(".waveflow-managed")
            .join(format!("{hash}.flac"))
    }

    pub(super) async fn tracks(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM track WHERE library_id = ?")
            .bind(self.library.to_string())
            .fetch_one(self.state.db.pool())
            .await
            .unwrap()
    }

    /// Runs the publications waiting, after the one a report set off.
    pub(super) async fn publish(&self, blocked_too: bool) -> usize {
        self.state
            .services
            .publish_pending(blocked_too)
            .await
            .unwrap()
    }

    pub(super) async fn publication(
        &self,
        job: &str,
        action: &str,
        token: &str,
    ) -> axum::response::Response {
        send_json(
            &self.router,
            "POST",
            &format!(
                "/api/v2/libraries/{}/jobs/{job}/publication/{action}",
                self.library
            ),
            token,
            Some(serde_json::json!({})),
        )
        .await
    }

    /// A job of release `n` with `tracks` tracks, claimed, each track staged:
    /// (job, attempt, sessions in track order).
    pub(super) async fn staged(&self, n: u128, tracks: u128) -> (String, String, Vec<String>) {
        self.edition_of(n, tracks);
        let (job, attempt) = self.claimed(n).await;
        let mut sessions = Vec::new();
        for t in 1..=tracks {
            sessions.push(staged_one(self, &job, &attempt, 200 + 40 * t as usize).await);
        }
        (job, attempt, sessions)
    }
}

#[tokio::test]
async fn a_manifest_publishes_every_file_at_once() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    let finals = [
        fx.final_path(&sessions[0]).await,
        fx.final_path(&sessions[1]).await,
    ];
    let answer = fx
        .succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(answer["state"], "publishing");
    fx.publish(false).await;

    let summary = fx.job(&job).await;
    assert_eq!(summary["state"], "succeeded");
    assert_eq!(summary["delivery"]["delivered"], 2);
    assert_eq!(summary["delivery"]["total"], 2);
    assert_eq!(summary["delivery"]["missing"], serde_json::json!([]));
    assert!(summary["publication_blocked"].is_null());
    assert_eq!(fx.tracks().await, 2);
    // What a scan derives from its tracks is there with them: their artist
    // is in the listings.
    let credited: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM artist_role_stats WHERE library_id = ?")
            .bind(fx.library.to_string())
            .fetch_one(fx.state.db.pool())
            .await
            .unwrap();
    assert!(credited > 0);
    // The sessions go, and their locks with them, just after their rows.
    fx.cleared().await;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while fx.state.services.tracked_upload_locks() > 0 {
        assert!(std::time::Instant::now() < deadline, "the locks went");
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    for (index, path) in finals.iter().enumerate() {
        assert!(path.exists(), "{path:?}");
        assert!(!fx.delivered(&sessions[index], "flac").exists());
        let relative = format!(
            ".waveflow-managed/{}",
            path.file_name().unwrap().to_str().unwrap()
        );
        let id: String =
            sqlx::query_scalar("SELECT id FROM track WHERE library_id = ? AND relative_path = ?")
                .bind(fx.library.to_string())
                .bind(&relative)
                .fetch_one(fx.state.db.pool())
                .await
                .unwrap();
        assert_eq!(summary["delivery"]["files"][index]["track_id"], id.as_str());
    }
    assert_eq!(fx.sessions().await, 0);
    // The member follows the same result.
    let mine = fx.mine(&fx.listener).await;
    assert_eq!(mine[0]["job"]["state"], "succeeded");
    assert_eq!(mine[0]["job"]["delivery"]["delivered"], 2);
    // The same report again answers what the first did; another conflicts.
    let again = fx
        .succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(again["state"], "publishing");
    fx.succeed(&job, &attempt, &[(1, &sessions[0])])
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
}

#[tokio::test]
async fn a_partial_delivery_says_what_is_missing() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    fx.edition_of(1, 3);
    let (job, attempt) = fx.claimed(1).await;
    let session = staged_one(&fx, &job, &attempt, 410).await;
    fx.succeed(&job, &attempt, &[(2, &session)])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    let summary = fx.job(&job).await;
    assert_eq!(summary["state"], "succeeded");
    assert_eq!(summary["delivery"]["delivered"], 1);
    assert_eq!(summary["delivery"]["total"], 3);
    let missing: Vec<_> = summary["delivery"]["missing"]
        .as_array()
        .unwrap()
        .iter()
        .map(|missing| missing["track_mbid"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(missing, [track(1).to_string(), track(3).to_string()]);
    assert_eq!(fx.tracks().await, 1);
}

#[tokio::test]
async fn a_manifest_must_name_what_this_attempt_staged() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    fx.edition_of(1, 3);
    let (job, attempt) = fx.claimed(1).await;
    let staged = staged_one(&fx, &job, &attempt, 300).await;
    let twin = staged_one(&fx, &job, &attempt, 360).await;
    // A file offered but never completed is not staged.
    let (bytes, hash) = flac(fx._dir.path(), 340);
    let open = fx
        .offer(&job, &attempt, &[(&hash, bytes.len() as i64, "flac")])
        .await[0]["session"]["session_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let entry =
        |t: u128, session: &str| serde_json::json!({"track_mbid": track(t), "session_id": session});
    let refused = [
        serde_json::json!([]),
        serde_json::json!([{"track_mbid": track(9), "session_id": staged}]),
        serde_json::json!([entry(1, &staged), entry(1, &twin)]),
        serde_json::json!([entry(1, &staged), entry(2, &staged)]),
        serde_json::json!([entry(1, &open)]),
        serde_json::json!([entry(1, &uuid::Uuid::new_v4().to_string())]),
        serde_json::json!([{"track_mbid": track(1)}]),
        serde_json::json!([{"track_mbid": track(1), "session_id": staged, "track_id": uuid::Uuid::new_v4()}]),
        serde_json::json!([{"track_mbid": track(1), "track_id": uuid::Uuid::new_v4()}]),
    ];
    for manifest in refused {
        fx.report_raw(
            &job,
            serde_json::json!({"attempt_id": attempt, "outcome": "succeeded", "manifest": manifest}),
        )
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    }
    // Without a manifest, and a manifest on another outcome.
    fx.report_raw(
        &job,
        serde_json::json!({"attempt_id": attempt, "outcome": "succeeded"}),
    )
    .await
    .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
    .await;
    fx.report_raw(
        &job,
        serde_json::json!({"attempt_id": attempt, "outcome": "not_found", "manifest": [entry(1, &staged)]}),
    )
    .await
    .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
    .await;
    // Nothing was accepted: the attempt still holds its job, and nothing
    // of a refused manifest was recorded.
    assert_eq!(fx.job(&job).await["state"], "delivering");
    let recorded: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM worker_publication_file")
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap();
    assert_eq!(recorded, 0);
    fx.succeed(&job, &attempt, &[(1, &staged)])
        .await
        .assert_status(StatusCode::OK)
        .await;
}

#[tokio::test]
async fn a_session_of_an_attempt_that_ended_publishes_nothing() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, first) = fx.claimed(1).await;
    let old = staged_one(&fx, &job, &first, 300).await;
    // The lease runs out: the job goes back to the queue, and a new attempt
    // takes it.
    fx.state
        .services
        .sweep_worker_jobs(now_ms() + 10 * 60 * 1000)
        .await
        .unwrap();
    let body = send_json(
        &fx.router,
        "POST",
        "/api/v2/worker/jobs/claim",
        &fx.worker_token,
        Some(serde_json::json!({"kinds": ["acquire.release"], "count": 1, "wait_seconds": 0})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    let second = body["jobs"][0]["attempt_id"].as_str().unwrap().to_owned();
    // The old attempt hears it is over, and its file goes.
    fx.succeed(&job, &first, &[(1, &old)])
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    fx.cleared().await;
    // A session of the old attempt the cleanup has not reached yet, open and
    // staged: the new attempt still cannot list it.
    let (bytes, hash) = flac(fx._dir.path(), 300);
    let lingering = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO worker_upload_session \
           (id, job_id, attempt_id, worker_id, declared_hash, declared_size, extension, \
            received_bytes, next_chunk, staged_at, created_at) \
         VALUES (?, ?, ?, ?, ?, ?, 'flac', ?, 1, ?, ?)",
    )
    .bind(&lingering)
    .bind(&job)
    .bind(&first)
    .bind(&fx.worker)
    .bind(&hash)
    .bind(bytes.len() as i64)
    .bind(bytes.len() as i64)
    .bind(now_ms())
    .bind(now_ms())
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    fx.succeed(&job, &second, &[(1, &lingering)])
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    assert_eq!(fx.job(&job).await["state"], "claimed");
    assert_eq!(fx.tracks().await, 0);
}

#[tokio::test]
async fn a_grant_withdrawn_before_the_point_of_decision_publishes_nothing() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let session = staged_one(&fx, &job, &attempt, 300).await;
    fx.grant(&fx.owner, &["job:acquire.release"])
        .await
        .assert_status(StatusCode::OK)
        .await;
    let refused = fx
        .succeed(&job, &attempt, &[(1, &session)])
        .await
        .assert_status(StatusCode::FORBIDDEN)
        .await;
    assert_eq!(refused["code"], "worker_delivery_not_granted");
    fx.cleared().await;
    assert!(!fx.delivered(&session, "flac").exists());
    assert_eq!(fx.tracks().await, 0);
}

#[tokio::test]
async fn publishing_is_past_every_revocation() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    // The second file's final path is taken, so the publication stops there
    // and the job stays `publishing` for as long as the test needs.
    let obstacle = fx.final_path(&sessions[1]).await;
    std::fs::create_dir_all(&obstacle).unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    let summary = fx.job(&job).await;
    assert_eq!(summary["state"], "publishing");
    assert_eq!(summary["publication_blocked"], "final_path_taken");

    // The worker's attempt is over; the server owns the files.
    let heartbeat = send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/worker/jobs/{job}/heartbeat"),
        &fx.worker_token,
        Some(serde_json::json!({"attempt_id": attempt, "phase": "delivering"})),
    )
    .await
    .assert_status(StatusCode::CONFLICT)
    .await;
    assert_eq!(heartbeat["code"], "worker_attempt_ended");
    // The lease and the limit no longer apply, a grant withdrawn takes
    // nothing back, and the job cannot be cancelled.
    fx.state
        .services
        .sweep_worker_jobs(now_ms() + 24 * 3_600_000)
        .await
        .unwrap();
    fx.grant(&fx.owner, &[])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.state.services.sweep_deliveries().await.unwrap();
    fx.decide(&job, "cancel", None)
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    assert_eq!(fx.job(&job).await["state"], "publishing");
    assert!(fx.delivered(&sessions[1], "flac").exists());
    assert_eq!(fx.tracks().await, 0);

    // Once the cause is gone, a retry publishes the whole manifest.
    std::fs::remove_dir(&obstacle).unwrap();
    fx.publication(&job, "retry", &fx.listener)
        .await
        .assert_status(StatusCode::NOT_FOUND)
        .await;
    let retried = fx
        .publication(&job, "retry", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert!(retried["publication_blocked"].is_null());
    fx.publish(false).await;
    assert_eq!(fx.job(&job).await["state"], "succeeded");
    assert_eq!(fx.tracks().await, 2);
    fx.publication(&job, "retry", &fx.owner)
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
}

#[tokio::test]
async fn a_publication_stopped_midway_shows_nothing_and_finishes_once_at_boot() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 12).await;
    // Stopped after the fourth of twelve renames.
    let obstacle = fx.final_path(&sessions[4]).await;
    std::fs::create_dir_all(&obstacle).unwrap();
    let files: Vec<_> = sessions
        .iter()
        .enumerate()
        .map(|(index, session)| (index as u128 + 1, session.as_str()))
        .collect();
    fx.succeed(&job, &attempt, &files)
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    for session in &sessions[..4] {
        assert!(fx.final_path(session).await.is_file());
    }
    // A scan meets the four renamed files, and writes no track for them.
    fx.scan().await;
    assert_eq!(fx.tracks().await, 0);
    assert_eq!(fx.job(&job).await["state"], "publishing");

    // The next boot finds the job and finishes it: the twelve, once.
    std::fs::remove_dir(&obstacle).unwrap();
    assert_eq!(fx.publish(true).await, 1);
    assert_eq!(fx.job(&job).await["state"], "succeeded");
    assert_eq!(fx.tracks().await, 12);
    fx.scan().await;
    assert_eq!(fx.tracks().await, 12);
    assert_eq!(fx.publish(true).await, 0);
}

#[tokio::test]
async fn a_final_path_holding_the_same_bytes_is_reused() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let session = staged_one(&fx, &job, &attempt, 300).await;
    // The same bytes reach the library in the meantime, and a track with
    // them.
    let target = fx.final_path(&session).await;
    std::fs::copy(fx.delivered(&session, "flac"), &target).unwrap();
    fx.scan().await;
    assert_eq!(fx.tracks().await, 1);
    fx.succeed(&job, &attempt, &[(1, &session)])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    let summary = fx.job(&job).await;
    assert_eq!(summary["state"], "succeeded");
    assert_eq!(fx.tracks().await, 1);
    assert!(target.is_file());
    // The staged copy, kept until the track was written, goes with its
    // session.
    fx.cleared().await;
    assert!(!fx.delivered(&session, "flac").exists());
    assert!(target.is_file());
    assert!(summary["delivery"]["files"][0]["track_id"].is_string());
}

#[tokio::test]
async fn a_file_the_library_already_holds_is_recorded_as_present() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let session = staged_one(&fx, &job, &attempt, 300).await;
    std::fs::copy(
        fx.delivered(&session, "flac"),
        fx.library_root().join("held.flac"),
    )
    .unwrap();
    fx.scan().await;
    let held: String = sqlx::query_scalar("SELECT id FROM track WHERE library_id = ?")
        .bind(fx.library.to_string())
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap();
    fx.report_raw(
        &job,
        serde_json::json!({
            "attempt_id": attempt,
            "outcome": "succeeded",
            "manifest": [{"track_mbid": track(1), "track_id": held}],
        }),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    fx.publish(false).await;
    let summary = fx.job(&job).await;
    assert_eq!(summary["state"], "succeeded");
    assert_eq!(summary["delivery"]["files"][0]["track_id"], held.as_str());
    assert_eq!(fx.tracks().await, 1);
    // The staged file left out of the manifest goes.
    fx.cleared().await;
    assert!(!fx.delivered(&session, "flac").exists());
}

/// A track of the library whose bytes are those of `session`, found by a scan.
async fn held_copy(fx: &Jobs, session: &str, name: &str) -> String {
    std::fs::copy(fx.delivered(session, "flac"), fx.library_root().join(name)).unwrap();
    fx.scan().await;
    sqlx::query_scalar("SELECT id FROM track WHERE library_id = ? AND relative_path = ?")
        .bind(fx.library.to_string())
        .bind(name)
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn a_manifest_names_each_file_once_in_either_form() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let session = staged_one(&fx, &job, &attempt, 300).await;
    let held = held_copy(&fx, &session, "held.flac").await;
    // The staged file and the track are the same bytes.
    fx.report_raw(
        &job,
        serde_json::json!({
            "attempt_id": attempt,
            "outcome": "succeeded",
            "manifest": [
                {"track_mbid": track(1), "session_id": session},
                {"track_mbid": track(2), "track_id": held},
            ],
        }),
    )
    .await
    .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
    .await;
    assert_eq!(fx.job(&job).await["state"], "delivering");
}

#[tokio::test]
async fn a_held_track_lost_before_the_publication_blocks_it() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let staged = staged_one(&fx, &job, &attempt, 300).await;
    let other = staged_one(&fx, &job, &attempt, 360).await;
    let held = held_copy(&fx, &other, "held.flac").await;
    let obstacle = fx.final_path(&staged).await;
    std::fs::create_dir_all(&obstacle).unwrap();
    fx.report_raw(
        &job,
        serde_json::json!({
            "attempt_id": attempt,
            "outcome": "succeeded",
            "manifest": [
                {"track_mbid": track(1), "session_id": staged},
                {"track_mbid": track(2), "track_id": held},
            ],
        }),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    fx.publish(false).await;
    assert_eq!(
        fx.job(&job).await["publication_blocked"],
        "final_path_taken"
    );
    // A scan found the held file gone in the meantime.
    sqlx::query("UPDATE track SET is_available = 0 WHERE id = ?")
        .bind(&held)
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    std::fs::remove_dir(&obstacle).unwrap();
    fx.publication(&job, "retry", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    let summary = fx.job(&job).await;
    assert_eq!(summary["state"], "publishing");
    assert_eq!(summary["publication_blocked"], "file_missing");
    assert_eq!(fx.tracks().await, 1);
}

#[tokio::test]
async fn a_track_restored_by_a_publication_survives_a_scan_already_running() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    let path = fx.final_path(&sessions[0]).await;
    let relative = path
        .strip_prefix(fx.library_root())
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    // The library once had this very file, unstamped, long gone.
    let earlier = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO track (id, library_id, relative_path, file_size, file_modified_at, \
           quick_hash, full_hash, title, duration_ms, is_available, unavailable_since, \
           created_at, updated_at) \
         VALUES (?, ?, ?, 1, 1, ?, ?, 'Earlier', 1, 0, 1, 1, 1)",
    )
    .bind(&earlier)
    .bind(fx.library.to_string())
    .bind(&relative)
    .bind("0".repeat(64))
    .bind("0".repeat(64))
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    // A scan starts, walks past the reserved path, and is still running.
    let scan = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO scan_job (id, library_id, trigger, status, created_at, started_at) \
         VALUES (?, ?, 'manual', 'running', ?, ?)",
    )
    .bind(scan.to_string())
    .bind(fx.library.to_string())
    .bind(now_ms())
    .bind(now_ms())
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    // Both before the report, which sets the publication going.
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert_eq!(fx.job(&job).await["state"], "succeeded");
    // The scan records its start once its walk is done, after the
    // publication.
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    sqlx::query("UPDATE scan_job SET started_at = ? WHERE id = ?")
        .bind(now_ms())
        .bind(scan.to_string())
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    // The publication revived the old row; the scan's end leaves it be.
    fx.state
        .db
        .mark_unseen_unavailable_within(fx.library, scan, None)
        .await
        .unwrap();
    let available: i64 = sqlx::query_scalar("SELECT is_available FROM track WHERE id = ?")
        .bind(&earlier)
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap();
    assert_eq!(available, 1);
}

#[tokio::test]
async fn a_staged_file_replaced_before_the_publication_blocks_it() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    // Another valid file where the first was staged.
    let (other, _) = flac(fx._dir.path(), 999);
    std::fs::write(fx.delivered(&sessions[0], "flac"), other).unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    let summary = fx.job(&job).await;
    assert_eq!(summary["state"], "publishing");
    assert_eq!(summary["publication_blocked"], "file_changed");
    assert_eq!(fx.tracks().await, 0);
}

#[tokio::test]
async fn a_held_track_changed_before_the_publication_blocks_it() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let staged = staged_one(&fx, &job, &attempt, 300).await;
    let other = staged_one(&fx, &job, &attempt, 360).await;
    let held = held_copy(&fx, &other, "held.flac").await;
    let obstacle = fx.final_path(&staged).await;
    std::fs::create_dir_all(&obstacle).unwrap();
    fx.report_raw(
        &job,
        serde_json::json!({
            "attempt_id": attempt,
            "outcome": "succeeded",
            "manifest": [
                {"track_mbid": track(1), "session_id": staged},
                {"track_mbid": track(2), "track_id": held},
            ],
        }),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    fx.publish(false).await;
    // A scan found other bytes at the held track's path since.
    sqlx::query("UPDATE track SET full_hash = ? WHERE id = ?")
        .bind("e".repeat(64))
        .bind(&held)
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    std::fs::remove_dir(&obstacle).unwrap();
    fx.publication(&job, "retry", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert_eq!(fx.job(&job).await["publication_blocked"], "file_changed");
}

#[tokio::test]
async fn a_scan_that_walked_before_a_publication_writes_over_its_track() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 1).await;
    let path = fx.final_path(&sessions[0]).await;
    let relative = path
        .strip_prefix(fx.library_root())
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/");
    fx.succeed(&job, &attempt, &[(1, &sessions[0])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert_eq!(fx.tracks().await, 1);
    // A scan that met the file before the publication's track existed, so
    // it knows no track there, writes its batch only now.
    let scan = fx
        .state
        .db
        .create_scan_job(fx.library, None, "manual")
        .await
        .unwrap();
    let mut input = catalog_input(1, "Walked Artist");
    input.relative_path = relative;
    let outcomes = fx
        .state
        .db
        .apply_catalog_tracks(
            fx.library,
            scan,
            &[waveflow_server::storage::catalog::CatalogApply {
                input,
                existing_id: None,
                moved: false,
                origin_device_id: None,
            }],
        )
        .await
        .unwrap();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(fx.tracks().await, 1);
}

#[tokio::test]
async fn a_staged_copy_outlives_the_file_found_in_its_place() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt, sessions) = fx.staged(1, 2).await;
    // A member's commit of the same bytes, not yet catalogued.
    let found = fx.final_path(&sessions[0]).await;
    std::fs::copy(fx.delivered(&sessions[0], "flac"), &found).unwrap();
    let obstacle = fx.final_path(&sessions[1]).await;
    std::fs::create_dir_all(&obstacle).unwrap();
    fx.succeed(&job, &attempt, &[(1, &sessions[0]), (2, &sessions[1])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert_eq!(
        fx.job(&job).await["publication_blocked"],
        "final_path_taken"
    );
    // That commit fails and takes its file back.
    std::fs::remove_file(&found).unwrap();
    std::fs::remove_dir(&obstacle).unwrap();
    fx.publication(&job, "retry", &fx.owner)
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    assert_eq!(fx.job(&job).await["state"], "succeeded");
    assert_eq!(fx.tracks().await, 2);
    assert!(found.is_file());
    // The kept copy goes with its session, and nothing else does.
    fx.cleared().await;
    assert!(!fx.delivered(&sessions[0], "flac").exists());
    assert!(found.is_file());
}

#[tokio::test]
async fn a_held_track_whose_file_changed_unseen_blocks_the_publication() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let staged = staged_one(&fx, &job, &attempt, 300).await;
    let other = staged_one(&fx, &job, &attempt, 360).await;
    let held = held_copy(&fx, &other, "held.flac").await;
    // Replaced on disk, and no scan has seen it: the row still says the
    // bytes the manifest accepted.
    std::fs::copy(
        fx.delivered(&staged, "flac"),
        fx.library_root().join("held.flac"),
    )
    .unwrap();
    fx.report_raw(
        &job,
        serde_json::json!({
            "attempt_id": attempt,
            "outcome": "succeeded",
            "manifest": [
                {"track_mbid": track(1), "session_id": staged},
                {"track_mbid": track(2), "track_id": held},
            ],
        }),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    fx.publish(false).await;
    let summary = fx.job(&job).await;
    assert_eq!(summary["state"], "publishing");
    assert_eq!(summary["publication_blocked"], "file_changed");
    assert_eq!(fx.tracks().await, 1);
}

#[tokio::test]
async fn a_publication_that_fails_is_blocked_and_the_next_one_publishes() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    // Two jobs, each stopped at its file, so that one pass takes both.
    let (failing, attempt, sessions) = fx.staged(1, 1).await;
    let refused = fx.final_path(&sessions[0]).await;
    std::fs::create_dir_all(&refused).unwrap();
    fx.succeed(&failing, &attempt, &[(1, &sessions[0])])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.edition_of(2, 1);
    let (next, attempt) = fx.claimed(2).await;
    let session = staged_one(&fx, &next, &attempt, 520).await;
    let obstacle = fx.final_path(&session).await;
    std::fs::create_dir_all(&obstacle).unwrap();
    fx.succeed(&next, &attempt, &[(1, &session)])
        .await
        .assert_status(StatusCode::OK)
        .await;
    // And a third, blocked and left so: nobody asks for it again.
    fx.edition_of(3, 1);
    let (waiting, attempt) = fx.claimed(3).await;
    let session = staged_one(&fx, &waiting, &attempt, 640).await;
    let in_the_way = fx.final_path(&session).await;
    std::fs::create_dir_all(&in_the_way).unwrap();
    fx.succeed(&waiting, &attempt, &[(1, &session)])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.publish(false).await;
    for job in [&failing, &next, &waiting] {
        assert_eq!(fx.job(job).await["publication_blocked"], "final_path_taken");
    }
    std::fs::remove_dir(&refused).unwrap();
    std::fs::remove_dir(&obstacle).unwrap();
    // The database refuses the first job's track, as a constraint would.
    let name = refused.file_name().unwrap().to_str().unwrap().to_owned();
    for statement in [
        "CREATE TABLE refused_path (path TEXT NOT NULL)",
        "CREATE TRIGGER refused BEFORE INSERT ON track \
         WHEN NEW.relative_path IN (SELECT path FROM refused_path) \
         BEGIN SELECT RAISE(ABORT, 'refused'); END",
    ] {
        sqlx::query(statement)
            .execute(fx.state.db.pool())
            .await
            .unwrap();
    }
    sqlx::query("INSERT INTO refused_path (path) VALUES (?)")
        .bind(format!(".waveflow-managed/{name}"))
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE worker_job SET updated_at = 0 WHERE id = ?")
        .bind(&failing)
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    // A pass that cannot even record the failure has not dealt with the
    // job: it publishes the next one, and the job still says its old reason.
    sqlx::query(
        "CREATE TRIGGER unmarked BEFORE UPDATE OF publication_blocked ON worker_job \
         WHEN NEW.publication_blocked = 'server_error' \
         BEGIN SELECT RAISE(ABORT, 'refused'); END",
    )
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    fx.publish(true).await;
    assert_eq!(
        fx.job(&failing).await["publication_blocked"],
        "final_path_taken"
    );
    assert_eq!(fx.job(&next).await["state"], "succeeded");
    sqlx::query("DROP TRIGGER unmarked")
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    // The next pass takes the failing one again, though it is blocked and
    // this is not the boot's pass, and records it. It takes no other blocked
    // one: the third, its cause gone too, waits for its owner or a boot.
    std::fs::remove_dir(&in_the_way).unwrap();
    fx.publish(false).await;
    let summary = fx.job(&failing).await;
    assert_eq!(summary["state"], "publishing");
    assert_eq!(summary["publication_blocked"], "server_error");
    assert_eq!(fx.job(&next).await["state"], "succeeded");
    let left = fx.job(&waiting).await;
    assert_eq!(left["state"], "publishing");
    assert_eq!(left["publication_blocked"], "final_path_taken");
    assert_eq!(fx.tracks().await, 1);
}
