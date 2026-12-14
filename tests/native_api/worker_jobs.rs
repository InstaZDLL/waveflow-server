//! What a library lets workers do, and the jobs its members ask for (RFC-033,
//! step 2): grants, policies, requests and the owner's decisions. The worker's
//! own calls are in `worker_claims`, over the fixture this file keeps.

use super::worker_catalogue::{release_json, track, Reply};
use super::*;

/// A library with an owner and a listener, a worker that said `hello`
/// declaring `job:acquire.release`, the library granting it that kind and
/// asking for manual approval of it.
pub(super) struct Jobs {
    pub _dir: tempfile::TempDir,
    pub state: waveflow_server::AppState,
    pub router: axum::Router,
    pub admin_session: String,
    pub owner: String,
    pub listener: String,
    pub library: uuid::Uuid,
    pub worker: String,
    pub worker_token: String,
    /// The fake MusicBrainz approvals read editions from.
    pub catalogue: super::worker_catalogue::Catalogue,
}

/// An ordinary account and an API token of its own, the row inserted as SQL
/// so no password is hashed for an account that never signs in.
pub(super) async fn user_token(
    state: &waveflow_server::AppState,
    username: &str,
) -> (uuid::Uuid, String) {
    let id = uuid::Uuid::new_v4();
    let now = now_ms();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, ?, 'this-account-never-authenticates', 'user', 0, ?, ?)",
    )
    .bind(id.to_string())
    .bind(username)
    .bind(now)
    .bind(now)
    .execute(state.db.pool())
    .await
    .unwrap();
    // Minted the way an administrator mints one for another account.
    let minter: Option<String> =
        sqlx::query_scalar("SELECT id FROM account WHERE role = 'admin' LIMIT 1")
            .fetch_optional(state.db.pool())
            .await
            .unwrap();
    let minter = match minter {
        Some(minter) => minter.parse().unwrap(),
        None => admin_with_api_token(state, "token-minter").await.0,
    };
    let (_record, secret) = state
        .services
        .create_api_token(
            minter,
            waveflow_server::services::MintingCredential::OPERATOR,
            username,
            "test fixture",
            &[],
        )
        .await
        .unwrap();
    (id, secret)
}

pub(super) async fn add_member(
    state: &waveflow_server::AppState,
    library: uuid::Uuid,
    user: uuid::Uuid,
    role: &str,
) {
    sqlx::query(
        "INSERT INTO library_member (library_id, user_id, role, created_at) VALUES (?, ?, ?, ?)",
    )
    .bind(library.to_string())
    .bind(user.to_string())
    .bind(role)
    .bind(now_ms())
    .execute(state.db.pool())
    .await
    .unwrap();
}

/// Registers a worker through the administration route and returns its id
/// and token.
pub(super) async fn register_worker(
    router: &axum::Router,
    admin_session: &str,
    name: &str,
    max_jobs: i64,
) -> (String, String) {
    let response = send_json(
        router,
        "POST",
        "/api/v2/admin/workers",
        admin_session,
        Some(serde_json::json!({"name": name, "max_jobs": max_jobs})),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let body = json_body(response).await;
    (
        body["id"].as_str().unwrap().to_owned(),
        body["secret"].as_str().unwrap().to_owned(),
    )
}

pub(super) async fn hello(
    router: &axum::Router,
    token: &str,
    capabilities: &[&str],
) -> serde_json::Value {
    let response = send_json(
        router,
        "POST",
        "/api/v2/worker/hello",
        token,
        Some(serde_json::json!({
            "protocols": ["1-draft"],
            "software": {"name": "fixture-worker", "version": "0.1.0"},
            "capabilities": capabilities,
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    json_body(response).await
}

/// What a release job needs of a worker, declared and granted: to fetch it,
/// and to deliver it.
pub(super) const RELEASE_WORKER: [&str; 2] = ["job:acquire.release", "library:deliver"];

/// A library that accepts uploads, with a worker that declares and is granted
/// what a release job needs, and releases under manual approval.
pub(super) async fn jobs_fixture() -> Jobs {
    jobs_fixture_with(|_| {}).await
}

/// The fixture over a configuration `adjust` changed first.
pub(super) async fn jobs_fixture_with(adjust: impl FnOnce(&mut waveflow_server::Config)) -> Jobs {
    let dir = tempfile::tempdir().unwrap();
    let mut config = waveflow_server::Config::for_data_dir(dir.path().join("data"));
    config.workers.enabled = true;
    adjust(&mut config);
    let state = waveflow_server::initialize(&config).await.unwrap();
    let catalogue = super::worker_catalogue::Catalogue::start(&state).await;
    let router = waveflow_server::app(&config, state.clone());
    let (admin, _api_token) = admin_with_api_token(&state, "jobs-admin").await;
    let admin_session = state
        .auth
        .issue_session_for_account(
            admin,
            "Jobs test",
            &[],
            waveflow_server::storage::database::SessionOrigin::Password,
            None,
            None,
        )
        .await
        .unwrap()
        .access_token;
    let (owner_id, owner) = user_token(&state, "jobs-owner").await;
    let (listener_id, listener) = user_token(&state, "jobs-listener").await;
    let music = config.data_dir.join("jobs-music");
    std::fs::create_dir_all(&music).unwrap();
    let library = state
        .db
        .create_library(
            owner_id,
            "Jobs library",
            &std::fs::canonicalize(&music).unwrap(),
            LibraryVisibility::Private,
            now_ms(),
        )
        .await
        .unwrap();
    add_member(&state, library, listener_id, "listener").await;
    let (worker, worker_token) = register_worker(&router, &admin_session, "fetcher", 4).await;
    hello(&router, &worker_token, &RELEASE_WORKER).await;
    let fixture = Jobs {
        _dir: dir,
        state,
        router,
        admin_session,
        owner,
        listener,
        library,
        worker,
        worker_token,
        catalogue,
    };
    // A release job ends in files, so it is handed only to a worker that
    // could deliver them, in a library that takes them.
    fixture.accept_uploads(true).await;
    fixture
        .grant(&fixture.owner, &RELEASE_WORKER)
        .await
        .assert_status(StatusCode::OK)
        .await;
    fixture.set_policy("manual").await;
    fixture
}

/// A response's status, checked with the body in the message when it is not
/// the one expected.
pub(super) trait Status {
    async fn assert_status(self, expected: StatusCode) -> serde_json::Value;
}

impl Status for axum::response::Response {
    async fn assert_status(self, expected: StatusCode) -> serde_json::Value {
        let status = self.status();
        let text = body_text(self).await;
        assert_eq!(status, expected, "{text}");
        serde_json::from_str(&text).unwrap_or(serde_json::Value::Null)
    }
}

pub(super) fn group(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(0x1000 + n)
}

pub(super) fn release(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(0x2000 + n)
}

/// An approval naming release `n`'s edition, which the fake MusicBrainz
/// files under group `n`.
pub(super) fn approval(release: uuid::Uuid) -> serde_json::Value {
    serde_json::json!({ "release_mbid": release })
}

impl Jobs {
    pub async fn grant(&self, token: &str, capabilities: &[&str]) -> axum::response::Response {
        send_json(
            &self.router,
            "PUT",
            &format!("/api/v2/libraries/{}/workers/{}", self.library, self.worker),
            token,
            Some(serde_json::json!({"capabilities": capabilities})),
        )
        .await
    }

    pub async fn set_policy(&self, policy: &str) {
        send_json(
            &self.router,
            "PUT",
            &format!("/api/v2/libraries/{}/job-policies", self.library),
            &self.owner,
            Some(serde_json::json!({"policies": [{"kind": "acquire.release", "policy": policy}]})),
        )
        .await
        .assert_status(StatusCode::OK)
        .await;
    }

    /// A request for a release group, by edition when `release` is given.
    pub async fn ask(
        &self,
        token: &str,
        group: uuid::Uuid,
        release: Option<uuid::Uuid>,
    ) -> axum::response::Response {
        send_json(
            &self.router,
            "POST",
            "/api/v2/requests",
            token,
            Some(serde_json::json!({
                "library_id": self.library,
                "kind": "acquire.release",
                "release_group_mbid": group,
                "release_mbid": release,
                "title": "Fixture Album",
                "artist": "Fixture Artist",
            })),
        )
        .await
    }

    /// Asks as the listener and returns the job's id.
    pub async fn asked(&self, group: uuid::Uuid) -> String {
        let body = self
            .ask(&self.listener, group, None)
            .await
            .assert_status(StatusCode::CREATED)
            .await;
        body["job"]["id"].as_str().unwrap().to_owned()
    }

    pub async fn decide(
        &self,
        job: &str,
        decision: &str,
        body: Option<serde_json::Value>,
    ) -> axum::response::Response {
        send_json(
            &self.router,
            "POST",
            &format!("/api/v2/libraries/{}/jobs/{job}/{decision}", self.library),
            &self.owner,
            Some(body.unwrap_or_else(|| serde_json::json!({}))),
        )
        .await
    }

    /// A job asked for and approved: queued for a worker.
    pub async fn queued(&self, n: u128) -> String {
        let job = self.asked(group(n)).await;
        self.decide(&job, "approve", Some(approval(release(n))))
            .await
            .assert_status(StatusCode::OK)
            .await;
        job
    }

    /// The first page of a member's requests.
    pub async fn mine(&self, token: &str) -> Vec<serde_json::Value> {
        let page = send_json(&self.router, "GET", "/api/v2/requests", token, None)
            .await
            .assert_status(StatusCode::OK)
            .await;
        page["requests"].as_array().unwrap().clone()
    }

    pub async fn job(&self, job: &str) -> serde_json::Value {
        send_json(
            &self.router,
            "GET",
            &format!("/api/v2/libraries/{}/jobs/{job}", self.library),
            &self.owner,
            None,
        )
        .await
        .assert_status(StatusCode::OK)
        .await
    }
}

#[tokio::test]
async fn a_request_waits_for_approval_and_approval_freezes_the_edition() {
    let fx = jobs_fixture().await;
    let job = fx.asked(group(1)).await;

    let pending = send_json(
        &fx.router,
        "GET",
        &format!("/api/v2/libraries/{}/jobs?state=pending", fx.library),
        &fx.owner,
        None,
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert!(pending["next_cursor"].is_null());
    let pending = &pending["jobs"];
    assert_eq!(pending.as_array().unwrap().len(), 1);
    assert_eq!(pending[0]["id"], job.as_str());
    assert_eq!(pending[0]["requests"][0]["username"], "jobs-listener");
    assert!(pending[0]["payload"].is_null());

    // A release job is approved with its edition, and the server reads that
    // edition itself: an approval naming none, for a request that named none,
    // is refused, and so is one MusicBrainz lists with no tracks, or with a
    // place taken twice.
    fx.decide(&job, "approve", None)
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    let one = || (track(1), uuid::Uuid::from_u128(0x3001), "One".to_owned());
    fx.catalogue.set(
        release(1),
        Reply::Release(release_json(release(1), group(1), &[])),
    );
    fx.decide(&job, "approve", Some(approval(release(1))))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    let mut twice = release_json(release(1), group(1), &[one(), one()]);
    twice["media"][0]["tracks"][1]["id"] = serde_json::json!(track(2));
    twice["media"][0]["tracks"][1]["position"] = serde_json::json!(1);
    fx.catalogue.set(release(1), Reply::Release(twice));
    fx.decide(&job, "approve", Some(approval(release(1))))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    // The edition as a client used to send it is no approval at all.
    fx.decide(
        &job,
        "approve",
        Some(serde_json::json!({"release": {"release_mbid": release(1)}})),
    )
    .await
    .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
    .await;
    fx.catalogue.set(
        release(1),
        Reply::Release(release_json(
            release(1),
            group(1),
            &[
                one(),
                (track(2), uuid::Uuid::from_u128(0x3002), "Two".into()),
            ],
        )),
    );

    let approved = fx
        .decide(&job, "approve", Some(approval(release(1))))
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(approved["state"], "queued");
    assert_eq!(approved["release_mbid"], release(1).to_string());
    assert_eq!(
        approved["payload"]["release"]["tracks"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(approved["payload"]["release"]["tracks"][1]["disc"], 1);
    // Frozen from what MusicBrainz answered, each track by its own identifier.
    let frozen = &approved["payload"]["release"];
    assert_eq!(frozen["tracks"][0]["track_mbid"], track(1).to_string());
    assert_eq!(frozen["tracks"][1]["title"], "Two");
    assert_eq!(frozen["artist"], "Fixture Artist & Guest");
    assert_eq!(
        approved["payload"]["release_group_mbid"],
        group(1).to_string()
    );

    // Approved once: a second approval has nothing to approve.
    fx.decide(&job, "approve", Some(approval(release(1))))
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;

    // The member follows the job through their own request.
    let mine = fx.mine(&fx.listener).await;
    assert_eq!(mine[0]["job"]["state"], "queued");
    assert_eq!(mine[0]["job"]["release_mbid"], release(1).to_string());

    let trail: Vec<String> = fx.job(&job).await["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|event| event["kind"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(trail, ["created", "request_attached", "approved"]);
    let audited: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_event WHERE kind = 'worker_job.approved' AND subject_id = ?",
    )
    .bind(&job)
    .fetch_one(fx.state.db.pool())
    .await
    .unwrap();
    assert_eq!(audited, 1);
}

#[tokio::test]
async fn only_the_owner_or_a_manager_decides_and_the_rest_hear_404() {
    let fx = jobs_fixture().await;
    let job = fx.asked(group(1)).await;
    let jobs = format!("/api/v2/libraries/{}/jobs", fx.library);
    let grant = format!("/api/v2/libraries/{}/workers/{}", fx.library, fx.worker);
    let policies = format!("/api/v2/libraries/{}/job-policies", fx.library);
    for (method, uri, body) in [
        ("GET", jobs.clone(), None),
        ("GET", format!("{jobs}/{job}"), None),
        (
            "POST",
            format!("{jobs}/{job}/approve"),
            Some(approval(release(1))),
        ),
        (
            "POST",
            format!("{jobs}/{job}/refuse"),
            Some(serde_json::json!({})),
        ),
        (
            "POST",
            format!("{jobs}/{job}/cancel"),
            Some(serde_json::json!({})),
        ),
        ("GET", grant.clone(), None),
        (
            "PUT",
            grant.clone(),
            Some(serde_json::json!({"capabilities": []})),
        ),
        ("GET", policies.clone(), None),
        (
            "PUT",
            policies.clone(),
            Some(serde_json::json!({"policies": []})),
        ),
    ] {
        send_json(&fx.router, method, &uri, &fx.listener, body)
            .await
            .assert_status(StatusCode::NOT_FOUND)
            .await;
    }
    assert_eq!(fx.job(&job).await["state"], "pending");

    // A manager may, as the owner does.
    let (manager_id, manager) = user_token(&fx.state, "jobs-manager").await;
    add_member(&fx.state, fx.library, manager_id, "manager").await;
    send_json(
        &fx.router,
        "POST",
        &format!("{jobs}/{job}/refuse"),
        &manager,
        None,
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(fx.job(&job).await["state"], "refused");

    // Someone who is not a member cannot ask, and learns nothing of the
    // library by trying.
    let (_stranger_id, stranger) = user_token(&fx.state, "jobs-stranger").await;
    fx.ask(&stranger, group(2), None)
        .await
        .assert_status(StatusCode::NOT_FOUND)
        .await;
}

#[tokio::test]
async fn a_library_says_which_kinds_may_be_asked_for() {
    let fx = jobs_fixture().await;
    let policies = send_json(
        &fx.router,
        "GET",
        &format!("/api/v2/libraries/{}/job-policies", fx.library),
        &fx.owner,
        None,
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(
        policies,
        serde_json::json!([{"kind": "acquire.release", "policy": "manual"}])
    );

    fx.set_policy("off").await;
    let refused = fx
        .ask(&fx.listener, group(1), None)
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    assert_eq!(refused["code"], "job_kind_off");

    // A kind this release does not offer is not a kind, and a policy is one
    // of three.
    for (kind, policy) in [("acquire.clip", "manual"), ("acquire.release", "always")] {
        send_json(
            &fx.router,
            "PUT",
            &format!("/api/v2/libraries/{}/job-policies", fx.library),
            &fx.owner,
            Some(serde_json::json!({"policies": [{"kind": kind, "policy": policy}]})),
        )
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    }
    let mut clip = serde_json::json!({
        "library_id": fx.library, "kind": "acquire.clip", "release_group_mbid": group(1),
        "title": "T", "artist": "A",
    });
    send_json(
        &fx.router,
        "POST",
        "/api/v2/requests",
        &fx.listener,
        Some(clip.clone()),
    )
    .await
    .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
    .await;
    clip["kind"] = serde_json::json!("acquire.release");
    clip["title"] = serde_json::json!("line\nbreak");
    fx.set_policy("manual").await;
    send_json(
        &fx.router,
        "POST",
        "/api/v2/requests",
        &fx.listener,
        Some(clip),
    )
    .await
    .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
    .await;
}

#[tokio::test]
async fn two_members_asking_for_one_record_share_one_job() {
    let fx = jobs_fixture().await;
    let job = fx.asked(group(1)).await;
    let joined = fx
        .ask(&fx.owner, group(1), None)
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    assert_eq!(joined["job"]["id"], job.as_str());
    // The same member asking twice is not a second request.
    fx.ask(&fx.listener, group(1), None)
        .await
        .assert_status(StatusCode::CONFLICT)
        .await;
    assert_eq!(fx.job(&job).await["requests"].as_array().unwrap().len(), 2);

    // Withdrawing one leaves the job to the other; withdrawing the last
    // before any worker claimed it cancels it.
    let mine = fx.mine(&fx.listener).await;
    let listener_request = mine[0]["id"].as_str().unwrap().to_owned();
    send_json(
        &fx.router,
        "DELETE",
        &format!("/api/v2/requests/{}", joined["id"].as_str().unwrap()),
        &fx.listener,
        None,
    )
    .await
    .assert_status(StatusCode::NOT_FOUND)
    .await;
    send_json(
        &fx.router,
        "DELETE",
        &format!("/api/v2/requests/{listener_request}"),
        &fx.listener,
        None,
    )
    .await
    .assert_status(StatusCode::NO_CONTENT)
    .await;
    assert_eq!(fx.job(&job).await["state"], "pending");
    send_json(
        &fx.router,
        "DELETE",
        &format!("/api/v2/requests/{}", joined["id"].as_str().unwrap()),
        &fx.owner,
        None,
    )
    .await
    .assert_status(StatusCode::NO_CONTENT)
    .await;
    let ended = fx.job(&job).await;
    assert_eq!(ended["state"], "cancelled");
    assert_eq!(
        ended["events"].as_array().unwrap().last().unwrap()["kind"],
        "abandoned"
    );
    send_json(
        &fx.router,
        "DELETE",
        &format!("/api/v2/requests/{listener_request}"),
        &fx.listener,
        None,
    )
    .await
    .assert_status(StatusCode::NOT_FOUND)
    .await;
}

#[tokio::test]
async fn a_request_without_an_edition_joins_only_a_single_live_one() {
    let fx = jobs_fixture().await;
    let first = fx.queued(1).await;
    // One live edition of the group: a request naming none joins it, and one
    // naming it does too.
    let joined = fx
        .ask(&fx.owner, group(1), None)
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    assert_eq!(joined["job"]["id"], first.as_str());
    let (other_id, other) = user_token(&fx.state, "jobs-other").await;
    add_member(&fx.state, fx.library, other_id, "listener").await;
    let named = fx
        .ask(&other, group(1), Some(release(1)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    assert_eq!(named["job"]["id"], first.as_str());

    // A second edition of the same group is a job of its own; then a request
    // naming none cannot choose between the two, and waits on its own.
    let (third_id, third) = user_token(&fx.state, "jobs-third").await;
    add_member(&fx.state, fx.library, third_id, "listener").await;
    let second = fx
        .ask(&third, group(1), Some(release(9)))
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    assert_ne!(second["job"]["id"], first.as_str());
    let (fourth_id, fourth) = user_token(&fx.state, "jobs-fourth").await;
    add_member(&fx.state, fx.library, fourth_id, "listener").await;
    let waiting = fx
        .ask(&fourth, group(1), None)
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    assert_ne!(waiting["job"]["id"], first.as_str());
    assert_ne!(waiting["job"]["id"], second["job"]["id"]);
    assert_eq!(waiting["job"]["state"], "pending");

    // The job a member asked for by edition takes that edition only, and two
    // live jobs never fetch one edition.
    let by_edition = second["job"]["id"].as_str().unwrap();
    fx.decide(by_edition, "approve", Some(approval(release(1))))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    // The job that named no edition, approved with one another job already
    // fetches, joins that job: one acquisition for both (`worker_review`).
    // For MusicBrainz, release 9 is the second edition of group 1.
    fx.catalogue.set(
        release(9),
        Reply::Release(release_json(
            release(9),
            group(1),
            &[(track(1), uuid::Uuid::from_u128(0x3001), "One".into())],
        )),
    );
    let group_job = waiting["job"]["id"].as_str().unwrap();
    let merged = fx
        .decide(group_job, "approve", Some(approval(release(9))))
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(merged["id"], by_edition);
    assert_eq!(fx.job(group_job).await["state"], "merged");
}

#[tokio::test]
async fn a_member_has_twenty_live_requests_in_a_library_at_most() {
    let fx = jobs_fixture().await;
    // The public limit, not the constant: the test holds the contract.
    let limit: u128 = 20;
    for n in 0..limit {
        fx.ask(&fx.listener, group(100 + n), None)
            .await
            .assert_status(StatusCode::CREATED)
            .await;
    }
    let refused = fx
        .ask(&fx.listener, group(100 + limit), None)
        .await
        .assert_status(StatusCode::TOO_MANY_REQUESTS)
        .await;
    assert_eq!(refused["code"], "request_limit_reached");
    // A request whose job ended no longer counts.
    let job = fx
        .ask(&fx.owner, group(100), None)
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    fx.decide(job["job"]["id"].as_str().unwrap(), "refuse", None)
        .await
        .assert_status(StatusCode::OK)
        .await;
    fx.ask(&fx.listener, group(100 + limit), None)
        .await
        .assert_status(StatusCode::CREATED)
        .await;
}

#[tokio::test]
async fn a_grant_says_what_is_granted_and_what_is_in_force() {
    let fx = jobs_fixture().await;
    // A worker that declares the kind and not the delivery.
    hello(&fx.router, &fx.worker_token, &["job:acquire.release"]).await;
    fx.grant(&fx.owner, &["job:acquire.release", "made:up"])
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
    let granted = fx
        .grant(
            &fx.owner,
            &[
                "library:deliver",
                "job:acquire.release",
                "job:acquire.release",
            ],
        )
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(
        granted["granted"],
        serde_json::json!(["job:acquire.release", "library:deliver"])
    );
    assert_eq!(
        granted["declared"],
        serde_json::json!(["job:acquire.release"])
    );
    // Granted but not declared is not in force.
    assert_eq!(
        granted["in_force"],
        serde_json::json!(["job:acquire.release"])
    );

    // The worker hears it library by library, as far as it declared it.
    let answer = hello(
        &fx.router,
        &fx.worker_token,
        &["job:acquire.release", "library:deliver"],
    )
    .await;
    assert_eq!(
        answer["libraries"],
        serde_json::json!([{"library_id": fx.library, "capabilities": ["job:acquire.release", "library:deliver"]}])
    );

    let listed = send_json(
        &fx.router,
        "GET",
        &format!("/api/v2/libraries/{}/workers", fx.library),
        &fx.owner,
        None,
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(listed[0]["name"], "fetcher");
    assert_eq!(
        listed[0]["in_force"],
        serde_json::json!(["job:acquire.release", "library:deliver"])
    );

    let withdrawn = fx
        .grant(&fx.owner, &[])
        .await
        .assert_status(StatusCode::OK)
        .await;
    assert_eq!(withdrawn["granted"], serde_json::json!([]));
    assert_eq!(
        hello(&fx.router, &fx.worker_token, &["job:acquire.release"]).await["libraries"],
        serde_json::json!([])
    );
    let kinds: Vec<String> = sqlx::query_scalar(
        "SELECT kind FROM audit_event WHERE subject_id = ? AND kind LIKE 'library.worker_%' ORDER BY id",
    )
    .bind(fx.library.to_string())
    .fetch_all(fx.state.db.pool())
    .await
    .unwrap();
    assert_eq!(
        kinds,
        [
            "library.worker_granted",
            "library.worker_granted",
            "library.worker_grant_withdrawn"
        ]
    );
}

#[tokio::test]
async fn a_request_follows_the_one_edition_even_beside_a_waiting_group_job() {
    let fx = jobs_fixture().await;
    // A request naming no edition waits on the group's job; another names an
    // edition, a job of its own. The one live edition is that second job.
    let group_job = fx.asked(group(1)).await;
    let edition_job = fx
        .ask(&fx.owner, group(1), Some(release(1)))
        .await
        .assert_status(StatusCode::CREATED)
        .await["job"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(edition_job, group_job);
    let (third_id, third) = user_token(&fx.state, "jobs-follower").await;
    add_member(&fx.state, fx.library, third_id, "listener").await;
    let joined = fx
        .ask(&third, group(1), None)
        .await
        .assert_status(StatusCode::CREATED)
        .await;
    assert_eq!(joined["job"]["id"], edition_job.as_str());

    // An edition named under another group does not join its job.
    let (fourth_id, fourth) = user_token(&fx.state, "jobs-mismatch").await;
    add_member(&fx.state, fx.library, fourth_id, "listener").await;
    fx.ask(&fourth, group(2), Some(release(1)))
        .await
        .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
        .await;
}

#[tokio::test]
async fn a_member_who_left_the_library_no_longer_follows_its_requests() {
    let fx = jobs_fixture().await;
    let job = fx.asked(group(1)).await;
    let request = fx.mine(&fx.listener).await[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    sqlx::query(
        "DELETE FROM library_member WHERE library_id = ? \
           AND user_id = (SELECT id FROM account WHERE username = 'jobs-listener')",
    )
    .bind(fx.library.to_string())
    .execute(fx.state.db.pool())
    .await
    .unwrap();
    assert!(fx.mine(&fx.listener).await.is_empty());
    send_json(
        &fx.router,
        "DELETE",
        &format!("/api/v2/requests/{request}"),
        &fx.listener,
        None,
    )
    .await
    .assert_status(StatusCode::NOT_FOUND)
    .await;
    assert_eq!(fx.job(&job).await["state"], "pending");
}

#[tokio::test]
async fn the_lists_come_a_page_at_a_time() {
    let fx = jobs_fixture().await;
    let mut asked = Vec::new();
    for n in 0..5 {
        asked.push(fx.asked(group(200 + n)).await);
    }
    let jobs = format!("/api/v2/libraries/{}/jobs", fx.library);
    let mut seen = Vec::new();
    let mut cursor: Option<String> = None;
    loop {
        let uri = match &cursor {
            Some(cursor) => format!("{jobs}?limit=2&cursor={cursor}"),
            None => format!("{jobs}?limit=2"),
        };
        let page = send_json(&fx.router, "GET", &uri, &fx.owner, None)
            .await
            .assert_status(StatusCode::OK)
            .await;
        let rows = page["jobs"].as_array().unwrap();
        assert!(rows.len() <= 2);
        seen.extend(
            rows.iter()
                .map(|job| job["id"].as_str().unwrap().to_owned()),
        );
        match page["next_cursor"].as_str() {
            Some(next) => cursor = Some(next.to_owned()),
            None => break,
        }
    }
    let mut expected = asked.clone();
    expected.sort();
    let mut got = seen.clone();
    got.sort();
    assert_eq!(got, expected, "every job once, over the pages");

    let requests = send_json(
        &fx.router,
        "GET",
        "/api/v2/requests?limit=3",
        &fx.listener,
        None,
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(requests["requests"].as_array().unwrap().len(), 3);
    let rest = send_json(
        &fx.router,
        "GET",
        &format!(
            "/api/v2/requests?limit=3&cursor={}",
            requests["next_cursor"].as_str().unwrap()
        ),
        &fx.listener,
        None,
    )
    .await
    .assert_status(StatusCode::OK)
    .await;
    assert_eq!(rest["requests"].as_array().unwrap().len(), 2);
    assert!(rest["next_cursor"].is_null());

    for bad in ["limit=0", "limit=201", "cursor=nonsense"] {
        send_json(&fx.router, "GET", &format!("{jobs}?{bad}"), &fx.owner, None)
            .await
            .assert_status(StatusCode::UNPROCESSABLE_ENTITY)
            .await;
    }
}
