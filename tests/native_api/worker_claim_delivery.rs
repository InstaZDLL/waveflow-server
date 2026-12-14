//! A job that ends in a delivery is handed only to a worker that could make
//! it (RFC-033 decision 5): one that declares and is granted `library:deliver`
//! beside the kind, in a library that accepts uploads. Over the fixture of
//! `worker_jobs`, whose own worker is such a one.

use super::worker_jobs::*;
use super::*;

/// What a worker that fetches releases and cannot deliver them declares, or
/// is granted.
const FETCHES_ONLY: [&str; 1] = ["job:acquire.release"];

impl Jobs {
    /// The release jobs a claim under `token` is handed at once.
    async fn handed(&self, token: &str) -> Vec<String> {
        let body = send_json(
            &self.router,
            "POST",
            "/api/v2/worker/jobs/claim",
            token,
            Some(serde_json::json!({"kinds": ["acquire.release"], "count": 4, "wait_seconds": 0})),
        )
        .await
        .assert_status(StatusCode::OK)
        .await;
        body["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|job| job["job_id"].as_str().unwrap().to_owned())
            .collect()
    }

    /// A second worker, declaring `declared` and granted `granted` in the
    /// fixture's library: its id and token.
    async fn second_worker(&self, declared: &[&str], granted: &[&str]) -> (String, String) {
        let (id, token) = register_worker(&self.router, &self.admin_session, "second", 4).await;
        hello(&self.router, &token, declared).await;
        self.grant_to(&id, granted).await;
        (id, token)
    }

    async fn grant_to(&self, worker: &str, capabilities: &[&str]) {
        send_json(
            &self.router,
            "PUT",
            &format!("/api/v2/libraries/{}/workers/{worker}", self.library),
            &self.owner,
            Some(serde_json::json!({"capabilities": capabilities})),
        )
        .await
        .assert_status(StatusCode::OK)
        .await;
    }

    /// The kinds `GET /api/v2/capabilities` offers the listener in the
    /// fixture's library.
    async fn offered_kinds(&self) -> serde_json::Value {
        send_json(
            &self.router,
            "GET",
            "/api/v2/capabilities",
            &self.listener,
            None,
        )
        .await
        .assert_status(StatusCode::OK)
        .await["libraries"][0]["job_kinds"]
            .clone()
    }
}

#[tokio::test]
async fn a_worker_that_cannot_deliver_is_not_handed_a_release() {
    let fx = jobs_fixture().await;
    // Granted and declaring the kind alone, as a claim once asked for no
    // more: the first to ask, and still not the one served.
    let (second, second_token) = fx.second_worker(&FETCHES_ONLY, &FETCHES_ONLY).await;
    let job = fx.queued(1).await;
    assert!(fx.handed(&second_token).await.is_empty());

    // Each half of the delivery missing in turn: granted but not declared,
    // then declared but not granted.
    fx.grant_to(&second, &RELEASE_WORKER).await;
    assert!(fx.handed(&second_token).await.is_empty(), "not declared");
    hello(&fx.router, &second_token, &RELEASE_WORKER).await;
    fx.grant_to(&second, &FETCHES_ONLY).await;
    assert!(fx.handed(&second_token).await.is_empty(), "not granted");
    // `library:deliver` without the kind is no more a claim than before.
    fx.grant_to(&second, &["library:deliver"]).await;
    assert!(
        fx.handed(&second_token).await.is_empty(),
        "kind not granted"
    );

    // Nothing of that touched the job, which the worker that can deliver
    // takes at its first attempt.
    let waiting = fx.job(&job).await;
    assert_eq!(waiting["state"], "queued");
    assert_eq!(waiting["attempts"], 0);
    assert_eq!(
        fx.handed(&fx.worker_token).await,
        std::slice::from_ref(&job)
    );
    assert_eq!(fx.job(&job).await["worker"]["name"], "fetcher");
}

#[tokio::test]
async fn a_release_waits_while_no_worker_could_deliver_it() {
    let fx = jobs_fixture().await;
    let nothing = serde_json::json!([]);
    let release = serde_json::json!([{ "kind": "acquire.release", "worker_online": true }]);
    assert_eq!(fx.offered_kinds().await, release);

    // The library's one worker loses the delivery: the kind is no longer
    // offered, and a job already queued stays where it is, uncounted.
    fx.grant(&fx.owner, &FETCHES_ONLY)
        .await
        .assert_status(StatusCode::OK)
        .await;
    let job = fx.queued(1).await;
    assert_eq!(fx.offered_kinds().await, nothing);
    assert!(fx.handed(&fx.worker_token).await.is_empty());
    let waiting = fx.job(&job).await;
    assert_eq!(waiting["state"], "queued");
    assert_eq!(waiting["attempts"], 0);

    // Granted again, in a library that stopped taking files: the delivery
    // would be refused there too, so neither is the job handed over nor the
    // kind offered.
    fx.grant(&fx.owner, &RELEASE_WORKER)
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.accept_uploads(false).await;
    assert_eq!(fx.offered_kinds().await, nothing);
    assert!(fx.handed(&fx.worker_token).await.is_empty());
    assert_eq!(fx.job(&job).await["state"], "queued");

    // Everything a delivery needs is back: offered, and handed over.
    fx.accept_uploads(true).await;
    assert_eq!(fx.offered_kinds().await, release);
    assert_eq!(fx.handed(&fx.worker_token).await, [job]);
}

/// A worker waiting on an empty claim is woken when the library opens to
/// uploads, as it is by a grant: the job it could not be handed is its own
/// from that moment, not from its next call.
#[tokio::test]
async fn a_library_opened_to_uploads_wakes_a_waiting_claim() {
    let fx = jobs_fixture().await;
    fx.accept_uploads(false).await;
    let job = fx.queued(1).await;
    let (router, token) = (fx.router.clone(), fx.worker_token.clone());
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
    assert!(!waiting.is_finished(), "the library takes no file yet");
    send_json(
        &fx.router,
        "PATCH",
        &format!("/api/v2/libraries/{}", fx.library),
        &fx.admin_session,
        Some(serde_json::json!({"accepts_uploads": true})),
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    let body = waiting.await.unwrap();
    assert_eq!(body["jobs"][0]["job_id"], job.as_str());
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}
