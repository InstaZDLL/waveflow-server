//! A worker's side of a job (RFC-033, step 2): claim, heartbeat, report, and
//! what ends an attempt when the worker does not — a lease run out, an
//! attempt past its limit, a worker disabled, a grant withdrawn.
//!
//! The first scenarios of RFC-033's conformance suite (decision 9): a fake
//! worker driving the contract over HTTP, as a worker author would.

use super::worker_jobs::*;
use super::*;

impl Jobs {
    async fn claim_as(&self, token: &str, kinds: &[&str], count: i64) -> axum::response::Response {
        send_json(
            &self.router,
            "POST",
            "/api/v2/worker/jobs/claim",
            token,
            Some(serde_json::json!({"kinds": kinds, "count": count, "wait_seconds": 0})),
        )
        .await
    }

    /// Claims as the fixture's worker and returns the jobs handed over.
    async fn claim(&self, count: i64) -> Vec<serde_json::Value> {
        let body = self
            .claim_as(&self.worker_token, &["acquire.release"], count)
            .await
            .assert_status(StatusCode::OK)
            .await;
        body["jobs"].as_array().unwrap().clone()
    }

    async fn heartbeat(&self, job: &serde_json::Value, phase: &str) -> axum::response::Response {
        send_json(
            &self.router,
            "POST",
            &format!("/api/v2/worker/jobs/{}/heartbeat", job["job_id"].as_str().unwrap()),
            &self.worker_token,
            Some(serde_json::json!({"attempt_id": job["attempt_id"], "phase": phase, "done": 10, "total": 100})),
        )
        .await
    }

    async fn report(
        &self,
        job: &serde_json::Value,
        report: serde_json::Value,
    ) -> axum::response::Response {
        let mut body = report;
        body["attempt_id"] = job["attempt_id"].clone();
        send_json(
            &self.router,
            "POST",
            &format!(
                "/api/v2/worker/jobs/{}/report",
                job["job_id"].as_str().unwrap()
            ),
            &self.worker_token,
            Some(body),
        )
        .await
    }

    async fn set_worker(&self, change: serde_json::Value) {
        send_json(
            &self.router,
            "PATCH",
            &format!("/api/v2/admin/workers/{}", self.worker),
            &self.admin_session,
            Some(change),
        )
        .await
        .assert_status(StatusCode::OK)
        .await;
    }
}

fn trail(job: &serde_json::Value) -> Vec<String> {
    job["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn a_worker_claims_heartbeats_and_reports_a_job() {
    let fx = jobs_fixture().await;
    let job = fx.queued(1).await;
    let claimed = fx.claim(4).await;
    assert_eq!(claimed.len(), 1);
    let attempt = &claimed[0];
    assert_eq!(attempt["job_id"], job.as_str());
    assert_eq!(attempt["attempt"], 1);
    assert_eq!(
        attempt["payload"]["release"]["release_mbid"],
        release(1).to_string()
    );
    assert_eq!(
        attempt["heartbeat_interval_ms"].as_i64().unwrap() * 2,
        waveflow_server::services::JOB_LEASE.as_millis() as i64
    );
    // Nothing left to hand over.
    assert!(fx.claim(4).await.is_empty());

    let first = fx
        .heartbeat(attempt, "searching")
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert!(
        first["lease_expires_at"].as_i64().unwrap()
            >= attempt["lease_expires_at"].as_i64().unwrap()
    );
    fx.heartbeat(attempt, "searching")
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.heartbeat(attempt, "downloading")
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.heartbeat(attempt, "dancing")
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    let held = fx.job(&job).await;
    assert_eq!(held["state"], "claimed");
    assert_eq!(held["phase"], "downloading");
    assert_eq!(held["worker"]["name"], "fetcher");

    // `failed` needs a code, and the codes are a fixed list.
    fx.report(attempt, serde_json::json!({"outcome": "failed"}))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    fx.report(
        attempt,
        serde_json::json!({"outcome": "not_found", "error_code": "bored"}),
    )
    .await
    .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
    .await;
    let report = serde_json::json!({
        "outcome": "not_found", "error_code": "quality_unavailable", "detail": "Only lossy copies",
    });
    let answer = fx
        .report(attempt, report.clone())
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(
        answer,
        serde_json::json!({"job_id": job, "state": "not_found"})
    );
    // The same report again answers what the first did; a different one for
    // the same attempt is a conflict.
    let again = fx
        .report(attempt, report)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(again, answer);
    fx.report(
        attempt,
        serde_json::json!({"outcome": "failed", "error_code": "internal"}),
    )
    .await
    .assert_status(StatusCode::CONFLICT)
    .await;

    let ended = fx.job(&job).await;
    assert_eq!(ended["state"], "not_found");
    assert_eq!(ended["error_code"], "quality_unavailable");
    assert_eq!(ended["error_detail"], "Only lossy copies");
    assert_eq!(
        trail(&ended),
        [
            "created",
            "request_attached",
            "approved",
            "claimed",
            "phase",
            "phase",
            "reported"
        ]
    );
    let mine = send_json(&fx.router, "GET", "/api/v2/requests", &fx.listener, None)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(mine[0]["job"]["state"], "not_found");
    assert_eq!(mine[0]["job"]["error_code"], "quality_unavailable");
}

#[tokio::test]
async fn succeeded_waits_for_delivery() {
    let fx = jobs_fixture().await;
    fx.queued(1).await;
    let attempt = fx.claim(1).await.remove(0);
    let refused = fx
        .report(&attempt, serde_json::json!({"outcome": "succeeded"}))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    assert_eq!(refused["code"], "delivery_unavailable");
    assert_eq!(
        fx.job(attempt["job_id"].as_str().unwrap()).await["state"],
        "claimed"
    );
}

#[tokio::test]
async fn a_cancelled_job_answers_410_and_a_lapsed_attempt_409() {
    let fx = jobs_fixture().await;
    let job = fx.queued(1).await;
    let attempt = fx.claim(1).await.remove(0);
    // Refusing is for a job no worker holds; cancelling stops one that is held.
    fx.decide(&job, "refuse", None)
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    fx.decide(&job, "cancel", None)
        .await
        .assert_status(StatusCode::OK)
        .await;
    // Stopped is what the attempt hears, whatever it reports.
    fx.report(&attempt, serde_json::json!({"outcome": "succeeded"}))
        .await
        .assert_status(StatusCode::GONE)
        .await;
    let stopped = fx
        .heartbeat(&attempt, "downloading")
        .await
        .assert_status(StatusCode::GONE)
        .await;
    assert_eq!(stopped["code"], "worker_job_stopped");
    fx.report(
        &attempt,
        serde_json::json!({"outcome": "failed", "error_code": "internal"}),
    )
    .await
    .assert_status(StatusCode::GONE)
    .await;
    fx.decide(&job, "cancel", None)
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;

    // A lease that ran out: the next call ends the attempt, and the job goes
    // back to the queue for another.
    let job = fx.queued(2).await;
    let lapsed = fx.claim(1).await.remove(0);
    sqlx::query("UPDATE worker_job SET lease_expires_at = 0 WHERE id = ?")
        .bind(&job)
        .execute(fx.state.db.pool())
        .await
        .unwrap();
    let ended = fx
        .heartbeat(&lapsed, "searching")
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    assert_eq!(ended["code"], "worker_attempt_ended");
    let retried = fx.claim(1).await.remove(0);
    assert_eq!(retried["job_id"], job.as_str());
    assert_eq!(retried["attempt"], 2);
    assert_ne!(retried["attempt_id"], lapsed["attempt_id"]);
    // The old attempt stays ended; the new one holds the job.
    fx.report(&lapsed, serde_json::json!({"outcome": "not_found"}))
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    fx.heartbeat(&retried, "searching")
        .await
        .assert_status(StatusCode::OK)
        .await;
}

#[tokio::test]
async fn a_job_whose_lease_runs_out_three_times_expires() {
    let fx = jobs_fixture().await;
    let job = fx.queued(1).await;
    let lease = waveflow_server::services::JOB_LEASE.as_millis() as i64;
    for attempt in 1..=3 {
        let claimed = fx.claim(1).await;
        assert_eq!(claimed.len(), 1, "attempt {attempt}");
        assert_eq!(claimed[0]["attempt"], attempt);
        let swept = fx
            .state
            .services
            .sweep_worker_jobs(now_ms() + lease + 1)
            .await
            .unwrap();
        assert_eq!(swept.requeued_or_expired, 1);
    }
    let expired = fx.job(&job).await;
    assert_eq!(expired["state"], "expired");
    assert_eq!(expired["attempts"], 3);
    assert!(fx.claim(1).await.is_empty());
    let mine = send_json(&fx.router, "GET", "/api/v2/requests", &fx.listener, None)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(mine[0]["job"]["state"], "expired");
}

#[tokio::test]
async fn an_attempt_past_its_limit_fails_timed_out() {
    let fx = jobs_fixture().await;
    let job = fx.queued(1).await;
    let attempt = fx.claim(1).await.remove(0);
    let limit = waveflow_server::services::JOB_ATTEMPT_LIMIT.as_millis() as i64;
    let swept = fx
        .state
        .services
        .sweep_worker_jobs(now_ms() + limit + 1)
        .await
        .unwrap();
    assert_eq!(swept.timed_out, 1);
    let failed = fx.job(&job).await;
    assert_eq!(failed["state"], "failed");
    assert_eq!(failed["error_code"], "timed_out");
    fx.heartbeat(&attempt, "downloading")
        .await
        .assert_status(StatusCode::GONE)
        .await;
}

#[tokio::test]
async fn a_claim_hands_over_only_what_is_declared_granted_and_within_max_jobs() {
    let fx = jobs_fixture().await;
    fx.queued(1).await;

    // A worker that has not said `hello` under its token has declared nothing.
    let (_quiet, quiet_token) = register_worker(&fx.router, &fx.admin_session, "quiet", 4).await;
    let refused = fx
        .claim_as(&quiet_token, &["acquire.release"], 1)
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    assert_eq!(refused["code"], "worker_hello_required");

    // Declared but not granted here: nothing.
    hello(&fx.router, &quiet_token, &["job:acquire.release"]).await;
    let body = fx
        .claim_as(&quiet_token, &["acquire.release"], 1)
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(body["jobs"], serde_json::json!([]));

    // Granted but no longer declared: nothing either.
    hello(&fx.router, &fx.worker_token, &["job:acquire.clip"]).await;
    assert!(fx.claim(1).await.is_empty());
    hello(&fx.router, &fx.worker_token, &["job:acquire.release"]).await;

    // An account's credential is not a worker's, and a malformed claim is
    // refused.
    fx.claim_as(&fx.owner, &["acquire.release"], 1)
        .await
        .assert_status(StatusCode::UNAUTHORIZED)
        .await;
    fx.claim_as(&fx.worker_token, &[], 1)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    fx.claim_as(&fx.worker_token, &["acquire.release"], 0)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;

    // `max_jobs` bounds what one worker holds: past it, a claim answers
    // nothing, at once, whatever it is willing to wait.
    fx.set_worker(serde_json::json!({"max_jobs": 1})).await;
    fx.queued(2).await;
    assert_eq!(fx.claim(4).await.len(), 1);
    let started = std::time::Instant::now();
    let body = send_json(
        &fx.router,
        "POST",
        "/api/v2/worker/jobs/claim",
        &fx.worker_token,
        Some(serde_json::json!({"kinds": ["acquire.release"], "wait_seconds": 20})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(body["jobs"], serde_json::json!([]));
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[tokio::test]
async fn an_empty_claim_waits_and_wakes_when_a_job_is_queued() {
    let fx = jobs_fixture().await;
    let job = fx.asked(group(1)).await;
    let router = fx.router.clone();
    let token = fx.worker_token.clone();
    let started = std::time::Instant::now();
    let waiting = tokio::spawn(async move {
        send_json(
            &router,
            "POST",
            "/api/v2/worker/jobs/claim",
            &token,
            Some(serde_json::json!({"kinds": ["acquire.release"], "wait_seconds": 20})),
        )
        .await
        .assert_status(StatusCode::OK)
        .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!waiting.is_finished(), "an empty claim waits");
    fx.decide(
        &job,
        "approve",
        Some(serde_json::json!({"release": edition(release(1))})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    let body = waiting.await.unwrap();
    assert_eq!(body["jobs"][0]["job_id"], job.as_str());
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

#[tokio::test]
async fn disabling_a_worker_or_withdrawing_its_grant_releases_its_attempts() {
    let fx = jobs_fixture().await;
    let job = fx.queued(1).await;
    let attempt = fx.claim(1).await.remove(0);
    fx.set_worker(serde_json::json!({"disabled": true})).await;
    let released = fx.job(&job).await;
    assert_eq!(released["state"], "queued");
    // Not the job's fault: the attempt does not count.
    assert_eq!(released["attempts"], 0);
    assert!(released["worker"].is_null());
    assert_eq!(trail(&released).last().unwrap(), "worker_disabled");
    fx.heartbeat(&attempt, "searching")
        .await
        .assert_status(StatusCode::UNAUTHORIZED)
        .await;

    fx.set_worker(serde_json::json!({"disabled": false})).await;
    let attempt = fx.claim(1).await.remove(0);
    assert_eq!(attempt["attempt"], 1);
    fx.grant(&fx.owner, &["catalog:read"])
        .await
        .assert_status(StatusCode::OK)
        .await;
    let released = fx.job(&job).await;
    assert_eq!(released["state"], "queued");
    assert_eq!(trail(&released).last().unwrap(), "grant_withdrawn");
    fx.heartbeat(&attempt, "searching")
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    assert!(fx.claim(1).await.is_empty());

    // A new token releases what the old one held.
    fx.grant(&fx.owner, &["job:acquire.release"])
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.claim(1).await.remove(0);
    send_json(
        &fx.router,
        "POST",
        &format!("/api/v2/admin/workers/{}/token", fx.worker),
        &fx.admin_session,
        None,
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    let released = fx.job(&job).await;
    assert_eq!(released["state"], "queued");
    assert_eq!(trail(&released).last().unwrap(), "token_rotated");
}

#[tokio::test]
async fn the_worker_routes_are_mounted_only_with_workers_on() {
    let (_dir, config, state) = test_app().await;
    let router = waveflow_server::app(&config, state.clone());
    for uri in [
        "/api/v2/worker/jobs/claim",
        "/api/v2/worker/jobs/00000000-0000-0000-0000-000000000001/heartbeat",
        "/api/v2/worker/jobs/00000000-0000-0000-0000-000000000001/report",
    ] {
        let response = send_json(
            &router,
            "POST",
            uri,
            "wfw_unused",
            Some(serde_json::json!({})),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{uri}");
    }
    // The owner's routes stay, so a library can be prepared before workers
    // are let in.
    let (_owner_id, owner) = user_token(&state, "prepared-owner").await;
    let response = send_json(&router, "GET", "/api/v2/requests", &owner, None).await;
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn the_document_names_the_worker_credential_on_the_worker_routes_only() {
    let fx = jobs_fixture().await;
    let document = json_body(
        fx.router
            .clone()
            .oneshot(Request::get("/openapi.json").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    for path in [
        "/api/v2/worker/jobs/claim",
        "/api/v2/worker/jobs/{job_id}/heartbeat",
        "/api/v2/worker/jobs/{job_id}/report",
    ] {
        let operation = &document["paths"][path]["post"];
        assert_eq!(
            operation["security"],
            serde_json::json!([{"worker": []}]),
            "{path}"
        );
    }
    // A member's and an owner's routes take an account's credential.
    for (path, method) in [
        ("/api/v2/requests", "post"),
        (
            "/api/v2/libraries/{library_id}/jobs/{job_id}/approve",
            "post",
        ),
        ("/api/v2/libraries/{library_id}/workers/{worker_id}", "put"),
    ] {
        let operation = &document["paths"][path][method];
        assert!(operation.is_object(), "{path}");
        assert_ne!(
            operation["security"],
            serde_json::json!([{"worker": []}]),
            "{path}"
        );
    }
    assert!(document["components"]["schemas"]["ReleaseEdition"].is_object());
}

#[tokio::test]
async fn a_job_a_disabled_worker_held_wakes_another_waiting_worker() {
    let fx = jobs_fixture().await;
    let job = fx.queued(1).await;
    fx.claim(1).await.remove(0);
    let (other, other_token) = register_worker(&fx.router, &fx.admin_session, "other", 4).await;
    hello(&fx.router, &other_token, &["job:acquire.release"]).await;
    send_json(
        &fx.router,
        "PUT",
        &format!("/api/v2/libraries/{}/workers/{other}", fx.library),
        &fx.owner,
        Some(serde_json::json!({"capabilities": ["job:acquire.release"]})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    let router = fx.router.clone();
    let started = std::time::Instant::now();
    let waiting = tokio::spawn(async move {
        send_json(
            &router,
            "POST",
            "/api/v2/worker/jobs/claim",
            &other_token,
            Some(serde_json::json!({"kinds": ["acquire.release"], "wait_seconds": 20})),
        )
        .await
        .assert_status(StatusCode::OK)
        .await
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!waiting.is_finished(), "nothing to hand over yet");
    fx.set_worker(serde_json::json!({"disabled": true})).await;
    let body = waiting.await.unwrap();
    assert_eq!(body["jobs"][0]["job_id"], job.as_str());
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}
