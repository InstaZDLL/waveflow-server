//! A worker handing files over (RFC-033 decision 6, first half): receiving
//! sessions bound to the attempt, the job's shared ceiling, staged files no
//! scan indexes, and what clears them when the attempt ends. Over the fixture
//! of `worker_jobs`.

use super::worker_jobs::*;
use super::*;

/// A tagged FLAC of a tone, its bytes and their hash.
pub(super) fn flac(dir: &std::path::Path, frequency: usize) -> (Vec<u8>, String) {
    let path = dir.join(format!("fixture-{frequency}.flac"));
    write_tagged_flac(&path, "Delivered", "Delivered Album", frequency);
    let bytes = std::fs::read(&path).unwrap();
    let hash = blake3::hash(&bytes).to_hex().to_string();
    (bytes, hash)
}

impl Jobs {
    /// Grants the fixture's worker the job kind and `library:deliver`, and
    /// opens the library to uploads.
    pub(super) async fn open_for_delivery(&self) {
        hello(
            &self.router,
            &self.worker_token,
            &["job:acquire.release", "library:deliver"],
        )
        .await;
        self.grant(&self.owner, &["job:acquire.release", "library:deliver"])
            .await
            .assert_status(StatusCode::OK)
            .await;
        self.accept_uploads(true).await;
    }

    pub(super) async fn accept_uploads(&self, accepts: bool) {
        sqlx::query("UPDATE library SET accepts_uploads = ? WHERE id = ?")
            .bind(accepts)
            .bind(self.library.to_string())
            .execute(self.state.db.pool())
            .await
            .unwrap();
    }

    /// A job approved and claimed by the fixture's worker: (job, attempt).
    pub(super) async fn claimed(&self, n: u128) -> (String, String) {
        let job = self.queued(n).await;
        let body = send_json(
            &self.router,
            "POST",
            "/api/v2/worker/jobs/claim",
            &self.worker_token,
            Some(serde_json::json!({"kinds": ["acquire.release"], "count": 1, "wait_seconds": 0})),
        )
        .await
        .assert_status(StatusCode::OK)
        .await;
        assert_eq!(body["jobs"][0]["job_id"], job.as_str());
        (
            job,
            body["jobs"][0]["attempt_id"].as_str().unwrap().to_owned(),
        )
    }

    pub(super) async fn offer_as(
        &self,
        token: &str,
        job: &str,
        attempt: &str,
        offers: &[(&str, i64, &str)],
    ) -> axum::response::Response {
        let offers: Vec<_> = offers
            .iter()
            .map(|(hash, size, extension)| {
                serde_json::json!({"full_hash": hash, "size_bytes": size, "extension": extension})
            })
            .collect();
        send_json(
            &self.router,
            "POST",
            &format!("/api/v2/worker/jobs/{job}/uploads"),
            token,
            Some(serde_json::json!({"attempt_id": attempt, "offers": offers})),
        )
        .await
    }

    pub(super) async fn offer(
        &self,
        job: &str,
        attempt: &str,
        offers: &[(&str, i64, &str)],
    ) -> Vec<serde_json::Value> {
        let body = self
            .offer_as(&self.worker_token, job, attempt, offers)
            .await
            .assert_status(StatusCode::OK)
            .await;
        body["verdicts"].as_array().unwrap().clone()
    }

    pub(super) async fn chunk(
        &self,
        session: &str,
        index: usize,
        bytes: &[u8],
    ) -> axum::response::Response {
        self.router
            .clone()
            .oneshot(
                Request::put(format!("/api/v2/worker/uploads/{session}/chunks/{index}"))
                    .header("authorization", format!("Bearer {}", self.worker_token))
                    .header("content-type", "application/octet-stream")
                    .body(Body::from(bytes.to_vec()))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    /// Sends every fragment of `bytes` to `session`, at its advertised size.
    pub(super) async fn send_all(&self, session: &serde_json::Value, bytes: &[u8]) {
        let size = session["chunk_bytes"].as_i64().unwrap() as usize;
        let id = session["session_id"].as_str().unwrap();
        for (index, part) in bytes.chunks(size).enumerate() {
            self.chunk(id, index, part)
                .await
                .assert_status(StatusCode::OK)
                .await;
        }
    }

    pub(super) async fn commit(&self, session: &str) -> axum::response::Response {
        send_json(
            &self.router,
            "POST",
            &format!("/api/v2/worker/uploads/{session}/commit"),
            &self.worker_token,
            None,
        )
        .await
    }

    pub(super) async fn session_state(&self, session: &str) -> axum::response::Response {
        send_json(
            &self.router,
            "GET",
            &format!("/api/v2/worker/uploads/{session}"),
            &self.worker_token,
            None,
        )
        .await
    }

    pub(super) fn delivered(&self, session: &str, extension: &str) -> std::path::PathBuf {
        self.library_root()
            .join(".waveflow-managed/.delivery")
            .join(format!("{session}.{extension}"))
    }

    pub(super) fn library_root(&self) -> std::path::PathBuf {
        self._dir.path().join("data").join("jobs-music")
    }

    /// Runs a scan of the whole library and waits for it.
    pub(super) async fn scan(&self) {
        let owner: String = sqlx::query_scalar(
            "SELECT user_id FROM library_member WHERE library_id = ? AND role = 'owner'",
        )
        .bind(self.library.to_string())
        .fetch_one(self.state.db.pool())
        .await
        .unwrap();
        let owner = owner.parse().unwrap();
        let library = self
            .state
            .db
            .library_for_user(owner, self.library)
            .await
            .unwrap()
            .unwrap();
        run_scan(&self.state, owner, library).await;
    }

    /// Checks that no call acts on `session` any more: the attempt's end
    /// heard, or the session already cleared by the cleanup that end set off.
    pub(super) async fn assert_over(&self, session: &str, ending: &str) {
        let response = self.session_state(session).await;
        let status = response.status();
        let code = json_body(response).await["code"].clone();
        assert!(
            (status == StatusCode::NOT_FOUND && code == "not_found") || code == ending,
            "{status} {code}"
        );
    }

    /// Waits for the cleanup set off in the background to clear every
    /// session.
    pub(super) async fn cleared(&self) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while self.sessions().await > 0 {
            assert!(std::time::Instant::now() < deadline, "the cleanup ran");
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }

    pub(super) async fn sessions(&self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM worker_upload_session")
            .fetch_one(self.state.db.pool())
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn a_delivered_file_is_staged_where_no_scan_finds_it() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let (bytes, hash) = flac(fx._dir.path(), 440);
    let size = bytes.len() as i64;

    let verdicts = fx.offer(&job, &attempt, &[(&hash, size, "flac")]).await;
    assert_eq!(verdicts[0]["decision"], "accepted");
    let session = verdicts[0]["session"].clone();
    let id = session["session_id"].as_str().unwrap().to_owned();
    assert_eq!(session["staged"], false);
    // The first session moves the job on, and says so on its trail.
    let detail = fx.job(&job).await;
    assert_eq!(detail["state"], "delivering");
    assert!(detail["events"]
        .as_array()
        .unwrap()
        .iter()
        .any(|event| event["kind"] == "delivering"));

    fx.send_all(&session, &bytes).await;
    let staged = fx.commit(&id).await.assert_status(StatusCode::OK).await;
    assert_eq!(staged["full_hash"], hash);
    assert_eq!(staged["size_bytes"], size);
    assert_eq!(std::fs::read(fx.delivered(&id, "flac")).unwrap(), bytes);
    // A commit repeated answers the same; the state says staged.
    fx.commit(&id).await.assert_status(StatusCode::OK).await;
    let state = fx
        .session_state(&id)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(state["staged"], true);
    // Offered again, the file is staged already: nothing more to send.
    let again = fx.offer(&job, &attempt, &[(&hash, size, "flac")]).await;
    assert_eq!(again[0]["decision"], "staged");
    assert_eq!(again[0]["session"]["session_id"], id.as_str());
    // A fragment after the commit is a conflict.
    fx.chunk(&id, 0, &bytes[..1])
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;

    // A scan of the whole library leaves the staged file out of the catalogue.
    fx.scan().await;
    let tracks: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM track WHERE library_id = ?")
        .bind(fx.library.to_string())
        .fetch_one(fx.state.db.pool())
        .await
        .unwrap();
    assert_eq!(tracks, 0);
}

#[tokio::test]
async fn a_session_answers_its_own_worker_and_no_other_credential() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let hash = "a".repeat(64);
    let verdicts = fx.offer(&job, &attempt, &[(&hash, 1000, "flac")]).await;
    let id = verdicts[0]["session"]["session_id"]
        .as_str()
        .unwrap()
        .to_owned();

    let (_other, other_token) = register_worker(&fx.router, &fx.admin_session, "other", 4).await;
    hello(&fx.router, &other_token, &["job:acquire.release"]).await;
    send_json(
        &fx.router,
        "GET",
        &format!("/api/v2/worker/uploads/{id}"),
        &other_token,
        None,
    )
    .await
    .assert_status(StatusCode::NOT_FOUND)
    .await;
    // Another worker cannot open sessions on an attempt it does not hold.
    fx.offer_as(
        &other_token,
        &job,
        &attempt,
        &[(&"b".repeat(64), 1000, "flac")],
    )
    .await
    .assert_status(StatusCode::CONFLICT)
    .await;
    // A member's credential opens no worker route, and a worker's opens no
    // member route.
    send_json(
        &fx.router,
        "GET",
        &format!("/api/v2/worker/uploads/{id}"),
        &fx.owner,
        None,
    )
    .await
    .assert_status(StatusCode::UNAUTHORIZED)
    .await;
    send_json(
        &fx.router,
        "GET",
        &format!("/api/v2/uploads/{id}"),
        &fx.worker_token,
        None,
    )
    .await
    .assert_status(StatusCode::UNAUTHORIZED)
    .await;
    // An identifier that names nothing is the same 404.
    fx.session_state(&uuid::Uuid::new_v4().to_string())
        .await
        .assert_status(StatusCode::NOT_FOUND)
        .await;
}

#[tokio::test]
async fn a_delivery_needs_the_grant_and_an_open_library() {
    let fx = jobs_fixture().await;
    let (job, attempt) = fx.claimed(1).await;
    let hash = "c".repeat(64);
    // `library:deliver` withdrawn after the claim, which asked for it: the
    // attempt holds its job, and its delivery is refused. Then the same of a
    // worker that stopped declaring it.
    fx.grant(&fx.owner, &["job:acquire.release"])
        .await
        .assert_status(StatusCode::OK)
        .await;
    let refused = fx
        .offer_as(&fx.worker_token, &job, &attempt, &[(&hash, 1000, "flac")])
        .await
        .assert_status(StatusCode::FORBIDDEN)
        .await;
    assert_eq!(refused["code"], "worker_delivery_not_granted");
    assert_eq!(fx.job(&job).await["state"], "claimed");
    fx.grant(&fx.owner, &RELEASE_WORKER)
        .await
        .assert_status(StatusCode::OK)
        .await;
    hello(&fx.router, &fx.worker_token, &["job:acquire.release"]).await;
    let refused = fx
        .offer_as(&fx.worker_token, &job, &attempt, &[(&hash, 1000, "flac")])
        .await
        .assert_status(StatusCode::FORBIDDEN)
        .await;
    assert_eq!(refused["code"], "worker_delivery_not_granted");
    assert_eq!(fx.job(&job).await["state"], "claimed");
    fx.open_for_delivery().await;
    let verdicts = fx.offer(&job, &attempt, &[(&hash, 1000, "flac")]).await;
    let id = verdicts[0]["session"]["session_id"]
        .as_str()
        .unwrap()
        .to_owned();
    // The library closes: every call on the session hears it.
    fx.accept_uploads(false).await;
    let closed = fx
        .session_state(&id)
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    assert_eq!(closed["code"], "library_closed");
    fx.chunk(&id, 0, &[0; 10])
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    // The grant withdrawn ends the attempt itself.
    fx.accept_uploads(true).await;
    fx.grant(&fx.owner, &["library:deliver"])
        .await
        .assert_status(StatusCode::OK)
        .await;
    // Ended, and its session closed in the background: whichever got there
    // first, nothing acts on it.
    fx.assert_over(&id, "worker_attempt_ended").await;
}

#[tokio::test]
async fn offers_are_answered_one_by_one() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let (a, b, c) = ("1".repeat(64), "2".repeat(64), "3".repeat(64));
    let verdicts = fx
        .offer(
            &job,
            &attempt,
            &[
                (&a, 1000, "txt"),
                (&b, 2 * 1024 * 1024, "flac"),
                (&c, 1000, "FLAC"),
            ],
        )
        .await;
    let decisions: Vec<_> = verdicts.iter().map(|v| v["decision"].clone()).collect();
    assert_eq!(decisions, ["unsupported_format", "too_large", "accepted"]);
    // One session per track of the edition, which lists two.
    let verdicts = fx
        .offer(&job, &attempt, &[(&a, 1000, "flac"), (&b, 1000, "flac")])
        .await;
    let decisions: Vec<_> = verdicts.iter().map(|v| v["decision"].clone()).collect();
    assert_eq!(decisions, ["accepted", "too_many_sessions"]);
    // A batch naming one file twice is malformed.
    fx.offer_as(
        &fx.worker_token,
        &job,
        &attempt,
        &[(&a, 1000, "flac"), (&a, 1000, "flac")],
    )
    .await
    .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
    .await;
}

#[tokio::test]
async fn bytes_the_library_holds_are_present_not_sent_again() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (bytes, hash) = flac(fx._dir.path(), 523);
    std::fs::write(fx.library_root().join("held.flac"), &bytes).unwrap();
    fx.scan().await;
    let (job, attempt) = fx.claimed(1).await;
    let verdicts = fx
        .offer(&job, &attempt, &[(&hash, bytes.len() as i64, "flac")])
        .await;
    assert_eq!(verdicts[0]["decision"], "present");
    assert!(verdicts[0]["track_id"].is_string());
    assert_eq!(fx.sessions().await, 0);
}

#[tokio::test]
async fn a_job_shares_one_ceiling_across_its_sessions() {
    // Room enough that only the job's ceiling can refuse.
    let fx = jobs_fixture_with(|config| {
        config.uploads.max_file_bytes = 8 * 1024 * 1024 * 1024;
        config.uploads.library_quota_bytes = 64 * 1024 * 1024 * 1024;
    })
    .await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let six = 6 * 1024 * 1024 * 1024_i64;
    let first = fx
        .offer(&job, &attempt, &[(&"d".repeat(64), six, "flac")])
        .await;
    assert_eq!(first[0]["decision"], "accepted");
    // A second batch counts the first one's reservation.
    let second = fx
        .offer(&job, &attempt, &[(&"e".repeat(64), six, "flac")])
        .await;
    assert_eq!(second[0]["decision"], "ceiling_exceeded");
    let fits = fx
        .offer(
            &job,
            &attempt,
            &[(&"e".repeat(64), 4 * 1024 * 1024 * 1024, "flac")],
        )
        .await;
    assert_eq!(fits[0]["decision"], "accepted");
    assert_eq!(
        waveflow_server::services::DELIVERY_CEILING_RELEASE,
        10 * 1024 * 1024 * 1024
    );
}

#[tokio::test]
async fn a_member_and_a_worker_share_the_library_quota() {
    let fx = jobs_fixture_with(|config| {
        config.uploads.library_quota_bytes = 1536 * 1024;
    })
    .await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let mib = 1024 * 1024_i64;
    let verdicts = fx
        .offer(&job, &attempt, &[(&"f".repeat(64), mib, "flac")])
        .await;
    assert_eq!(verdicts[0]["decision"], "accepted");
    // The worker's reservation counts against the member's offer.
    let member = send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/libraries/{}/uploads", fx.library),
        &fx.owner,
        Some(serde_json::json!({"offers": [
            {"full_hash": "9".repeat(64), "size_bytes": mib, "extension": "flac"}
        ]})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(member["verdicts"][0]["decision"], "quota_exceeded");
    let verdicts = fx
        .offer(&job, &attempt, &[(&"0".repeat(64), mib, "flac")])
        .await;
    assert_eq!(verdicts[0]["decision"], "quota_exceeded");
}

#[tokio::test]
async fn a_file_that_is_not_what_was_announced_is_dropped() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    // Bytes that hash as announced but are no audio file.
    let noise = vec![7u8; 5000];
    let noise_hash = blake3::hash(&noise).to_hex().to_string();
    // Bytes that are not those announced.
    let (bytes, _) = flac(fx._dir.path(), 660);
    let verdicts = fx
        .offer(
            &job,
            &attempt,
            &[
                (&noise_hash, noise.len() as i64, "flac"),
                (&"4".repeat(64), bytes.len() as i64, "flac"),
            ],
        )
        .await;
    for (verdict, bytes) in verdicts.iter().zip([&noise, &bytes]) {
        let session = &verdict["session"];
        let id = session["session_id"].as_str().unwrap();
        fx.send_all(session, bytes).await;
        fx.commit(id)
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
            .await;
        assert!(!fx.delivered(id, "flac").exists());
        fx.session_state(id)
            .await
            .assert_status(StatusCode::NOT_FOUND)
            .await;
    }
    assert_eq!(fx.sessions().await, 0);
}

#[tokio::test]
async fn fragments_arrive_in_order_and_at_their_size() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    // Bytes, not audio: nothing here reaches the commit that reads them.
    let bytes = vec![3u8; 100 * 1024];
    let hash = blake3::hash(&bytes).to_hex().to_string();
    let verdicts = fx
        .offer(&job, &attempt, &[(&hash, bytes.len() as i64, "flac")])
        .await;
    let session = &verdicts[0]["session"];
    let id = session["session_id"].as_str().unwrap();
    let size = session["chunk_bytes"].as_i64().unwrap() as usize;
    assert!(bytes.len() > size, "the fixture spans two fragments");
    fx.chunk(id, 1, &bytes[size..])
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    fx.chunk(id, 0, &bytes[..size - 1])
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    fx.commit(id)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    fx.chunk(id, 0, &bytes[..size])
        .await
        .assert_status(StatusCode::OK)
        .await;
    // A fragment already written is answered again.
    let again = fx
        .chunk(id, 0, &bytes[..size])
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(again["next_chunk"], 1);
}

/// Stages one file for the attempt and returns its session.
pub(super) async fn staged_one(fx: &Jobs, job: &str, attempt: &str, frequency: usize) -> String {
    let (bytes, hash) = flac(fx._dir.path(), frequency);
    let verdicts = fx
        .offer(job, attempt, &[(&hash, bytes.len() as i64, "flac")])
        .await;
    let session = verdicts[0]["session"].clone();
    fx.send_all(&session, &bytes).await;
    let id = session["session_id"].as_str().unwrap().to_owned();
    fx.commit(&id).await.assert_status(StatusCode::OK).await;
    id
}

#[tokio::test]
async fn an_attempt_reported_leaves_nothing_staged() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let id = staged_one(&fx, &job, &attempt, 300).await;
    send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/worker/jobs/{job}/report"),
        &fx.worker_token,
        Some(serde_json::json!({"attempt_id": attempt, "outcome": "not_found"})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    // Its file goes without waiting for the sweep, and without another call:
    // asking about the session would set the cleanup off itself.
    fx.cleared().await;
    assert!(!fx.delivered(&id, "flac").exists());
    assert_eq!(fx.sessions().await, 0);
    fx.session_state(&id)
        .await
        .assert_status(StatusCode::NOT_FOUND)
        .await;
}

#[tokio::test]
async fn a_job_cancelled_mid_delivery_clears_what_was_staged() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let id = staged_one(&fx, &job, &attempt, 350).await;
    fx.decide(&job, "cancel", None)
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.cleared().await;
    assert!(!fx.delivered(&id, "flac").exists());
    fx.session_state(&id)
        .await
        .assert_status(StatusCode::NOT_FOUND)
        .await;
}

#[tokio::test]
async fn a_session_is_over_as_soon_as_its_attempt_is() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let id = staged_one(&fx, &job, &attempt, 375).await;
    send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/worker/jobs/{job}/report"),
        &fx.worker_token,
        Some(serde_json::json!({"attempt_id": attempt, "outcome": "failed", "error_code": "internal"})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    // Whether or not the cleanup got there first, nothing acts on it.
    fx.assert_over(&id, "worker_attempt_ended").await;
    fx.chunk(&id, 0, &[0; 10]).await;
    fx.cleared().await;
}

#[tokio::test]
async fn a_replaced_attempt_leaves_nothing_behind_on_a_job_still_held() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let id = staged_one(&fx, &job, &attempt, 425).await;
    // Another attempt holds the job, which never left `delivering`: what the
    // first one staged is no one's any more.
    sqlx::query("UPDATE worker_job SET attempt_id = ? WHERE id = ?")
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(&job)
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    assert_eq!(fx.job(&job).await["state"], "delivering");
    assert_eq!(fx.state.services.sweep_deliveries().await.unwrap(), 1);
    assert!(!fx.delivered(&id, "flac").exists());
    assert_eq!(fx.sessions().await, 0);
}

#[tokio::test]
async fn a_lease_lost_requeues_the_job_and_the_next_attempt_starts_from_nothing() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let id = staged_one(&fx, &job, &attempt, 400).await;
    // The lease runs out: the sweep requeues the job and clears the file.
    let later = now_ms() + 10 * 60 * 1000;
    fx.state.services.sweep_worker_jobs(later).await.unwrap();
    fx.cleared().await;
    assert!(!fx.delivered(&id, "flac").exists());
    assert_eq!(fx.job(&job).await["state"], "queued");
    // The next attempt's ceiling and tracks count nothing of the first.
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
    let next = body["jobs"][0]["attempt_id"].as_str().unwrap().to_owned();
    assert_ne!(next, attempt);
    let offers = fx
        .offer(
            &job,
            &next,
            &[(&"5".repeat(64), 10, "flac"), (&"6".repeat(64), 10, "flac")],
        )
        .await;
    assert!(offers.iter().all(|v| v["decision"] == "accepted"));
}

#[tokio::test]
async fn a_worker_disabled_clears_its_attempts_files() {
    let fx = jobs_fixture().await;
    fx.open_for_delivery().await;
    let (job, attempt) = fx.claimed(1).await;
    let id = staged_one(&fx, &job, &attempt, 450).await;
    send_json(
        &fx.router,
        "PATCH",
        &format!("/api/v2/admin/workers/{}", fx.worker),
        &fx.admin_session,
        Some(serde_json::json!({"disabled": true})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    // Cleared in the background, without a sweep's tick.
    fx.cleared().await;
    assert!(!fx.delivered(&id, "flac").exists());
}

#[tokio::test]
async fn the_delivery_routes_take_the_workers_credential() {
    let fx = jobs_fixture().await;
    let document = json_body(
        fx.router
            .clone()
            .oneshot(Request::get("/openapi.json").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    for (path, method) in [
        ("/api/v2/worker/jobs/{job_id}/uploads", "post"),
        ("/api/v2/worker/uploads/{session_id}", "get"),
        ("/api/v2/worker/uploads/{session_id}/chunks/{index}", "put"),
        ("/api/v2/worker/uploads/{session_id}/commit", "post"),
    ] {
        assert_eq!(
            document["paths"][path][method]["security"],
            serde_json::json!([{"worker": []}]),
            "{path}"
        );
    }
}
