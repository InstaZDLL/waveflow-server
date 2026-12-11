//! The update check (RFC-028): nothing is sent until it is on, an
//! administrator decides under `ask`, and a manifest is read as a verdict.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use waveflow_server::config::{Config, UpdateCheckPolicy};
use waveflow_server::remote::update_check::{running_version, Channel};

use super::*;

/// The manifests a fake download host serves, and how many it was asked for.
#[derive(Clone, Default)]
struct Host {
    answers: Arc<Mutex<std::collections::HashMap<String, (StatusCode, String)>>>,
    requests: Arc<AtomicUsize>,
    /// Holds every answer back far longer than any check waits.
    stalled: Arc<std::sync::atomic::AtomicBool>,
}

impl Host {
    /// Serves the host on a loopback port and returns it with its address.
    async fn start() -> (Self, String) {
        let host = Self::default();
        let served = host.clone();
        let router = axum::Router::new().route(
            "/{file}",
            axum::routing::get(
                move |axum::extract::Path(file): axum::extract::Path<String>| {
                    let served = served.clone();
                    async move {
                        served.requests.fetch_add(1, Ordering::SeqCst);
                        if served.stalled.load(Ordering::SeqCst) {
                            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
                        }
                        served
                            .answers
                            .lock()
                            .unwrap()
                            .get(&file)
                            .cloned()
                            .unwrap_or((StatusCode::NOT_FOUND, String::new()))
                    }
                },
            ),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        (host, format!("http://{address}"))
    }

    /// Answers `file` with this status and body from now on.
    fn serve(&self, file: &str, status: StatusCode, body: String) {
        self.answers
            .lock()
            .unwrap()
            .insert(file.to_owned(), (status, body));
    }

    /// Answers `file` with a coherent manifest naming `version`.
    fn serve_version(&self, file: &str, version: &str) {
        self.serve(
            file,
            StatusCode::OK,
            serde_json::json!({
                "version": version,
                "tag": format!("v{version}"),
                "published_at": "2026-11-06T06:53:33Z",
                "page": format!("https://github.com/InstaZDLL/waveflow-server/releases/tag/v{version}"),
                "notes": format!("https://download.waveflow.app/server/releases/v{version}/RELEASE-NOTES.md"),
            })
            .to_string(),
        );
    }

    /// How many requests the host has received, whatever they asked for.
    fn requests(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }
}

/// An instance under `policy`, its manifests at `base_url`, with an
/// administrator and a listener who authenticate by API token.
struct Instance {
    _temp: tempfile::TempDir,
    state: waveflow_server::AppState,
    router: axum::Router,
    admin_token: String,
    listener_token: String,
}

impl Instance {
    /// An instance with the check's default timeout.
    async fn new(policy: UpdateCheckPolicy, base_url: &str) -> Self {
        Self::with_timeout(policy, base_url, std::time::Duration::from_secs(5)).await
    }

    /// An instance whose check gives up after `timeout`.
    async fn with_timeout(
        policy: UpdateCheckPolicy,
        base_url: &str,
        timeout: std::time::Duration,
    ) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let mut config = Config::for_data_dir(temp.path().join("data"));
        config.update_check.policy = policy;
        config.update_check.base_url = base_url.to_owned();
        config.update_check.timeout = timeout;
        let state = waveflow_server::initialize(&config).await.unwrap();
        // Inserted rather than created, so no literal reaches a cryptographic
        // call: these accounts authenticate by API token.
        let admin = uuid::Uuid::new_v4();
        let listener = uuid::Uuid::new_v4();
        for (id, username, role) in [
            (admin, "update-admin", "admin"),
            (listener, "update-listener", "user"),
        ] {
            sqlx::query(
                "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
                 VALUES (?, ?, 'this-account-never-authenticates', ?, 0, ?, ?)",
            )
            .bind(id.to_string())
            .bind(username)
            .bind(role)
            .bind(now_ms())
            .bind(now_ms())
            .execute(state.db.pool())
            .await
            .unwrap();
        }
        let (_record, admin_token) = state
            .services
            .create_api_token(
                admin,
                waveflow_server::services::MintingCredential::OPERATOR,
                "update-admin",
                "updates",
                &[],
            )
            .await
            .unwrap();
        let (_record, listener_token) = state
            .services
            // Minted by the administrator: only one mints a token here.
            .create_api_token(
                admin,
                waveflow_server::services::MintingCredential::OPERATOR,
                "update-listener",
                "updates",
                &[],
            )
            .await
            .unwrap();
        let router = waveflow_server::app(&config, state.clone());
        Self {
            _temp: temp,
            state,
            router,
            admin_token,
            listener_token,
        }
    }

    /// One request to the route, as the token's account, and its decoded answer.
    async fn call(
        &self,
        method: Method,
        token: &str,
        body: Option<serde_json::Value>,
    ) -> (StatusCode, serde_json::Value) {
        let mut request = Request::builder()
            .method(method)
            .uri("/api/v2/server/update")
            .header("authorization", format!("Bearer {token}"));
        let body = match body {
            Some(value) => {
                request = request.header("content-type", "application/json");
                Body::from(value.to_string())
            }
            None => Body::empty(),
        };
        let response = self
            .router
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, value)
    }

    /// What the route tells the administrator, asserted to be a 200.
    async fn status(&self) -> serde_json::Value {
        let (status, body) = self.call(Method::GET, &self.admin_token, None).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    /// The administrator's answer to the question, as the web client sends it.
    async fn answer(&self, enabled: bool) -> (StatusCode, serde_json::Value) {
        self.call(
            Method::PUT,
            &self.admin_token,
            Some(serde_json::json!({ "enabled": enabled })),
        )
        .await
    }

    /// One check, as the background task runs it; whether a request was made.
    async fn check(&self) -> bool {
        self.state.services.check_for_update().await.unwrap()
    }
}

const NEWER: &str = "99.0.0";

/// The manifest this build reads: `beta.json` when `Cargo.toml` names a
/// pre-release, `stable.json` otherwise. The tests serve it rather than name
/// one, so they hold on a release candidate as on a release.
fn channel() -> Channel {
    Channel::of(&running_version())
}

/// The file name of [`channel`]'s manifest.
fn own_manifest() -> String {
    format!("{}.json", channel().as_str())
}

/// The manifest this build must not read.
fn other_manifest() -> &'static str {
    match channel() {
        Channel::Stable => "beta.json",
        Channel::Beta => "stable.json",
    }
}

/// Under `ask`, no request leaves before an administrator's yes.
#[tokio::test]
async fn nothing_is_sent_until_an_administrator_answers() {
    let (host, base_url) = Host::start().await;
    host.serve_version(&own_manifest(), NEWER);
    let instance = Instance::new(UpdateCheckPolicy::Ask, &base_url).await;

    assert!(!instance.check().await, "no request before an answer");
    assert_eq!(host.requests(), 0);
    let status = instance.status().await;
    assert_eq!(status["policy"], "ask");
    assert_eq!(status["decision"], serde_json::Value::Null);
    assert_eq!(status["enabled"], false);
    assert_eq!(status["latest"], serde_json::Value::Null);
    assert_eq!(status["update_available"], false);
    assert_eq!(status["current"], env!("CARGO_PKG_VERSION"));
}

/// A yes is stored, and the check reads its own channel and reports the version.
#[tokio::test]
async fn a_yes_checks_and_reports_a_newer_version() {
    let (host, base_url) = Host::start().await;
    host.serve_version(&own_manifest(), NEWER);
    // A version the test would see if the other channel were read.
    host.serve_version(other_manifest(), "100.0.0");
    let instance = Instance::new(UpdateCheckPolicy::Ask, &base_url).await;

    let (code, answered) = instance.answer(true).await;
    assert_eq!(code, StatusCode::OK, "{answered}");
    assert_eq!(answered["decision"], true);
    assert_eq!(answered["enabled"], true);

    assert!(instance.check().await);
    // A server reads its own channel's manifest, and only it.
    assert_eq!(host.requests(), 1);
    let status = instance.status().await;
    assert_eq!(status["channel"], channel().as_str());
    assert_eq!(status["latest"]["version"], NEWER);
    assert_eq!(status["latest"]["tag"], format!("v{NEWER}"));
    assert_eq!(status["update_available"], true);
    assert_eq!(status["failure"], serde_json::Value::Null);
    assert!(status["checked_at"].as_i64().is_some());
}

/// Only a newer version is an update.
#[tokio::test]
async fn the_running_version_or_an_older_one_is_not_an_update() {
    let (host, base_url) = Host::start().await;
    let instance = Instance::new(UpdateCheckPolicy::On, &base_url).await;
    for version in [env!("CARGO_PKG_VERSION"), "2.0.0"] {
        host.serve_version(&own_manifest(), version);
        assert!(instance.check().await);
        let status = instance.status().await;
        assert_eq!(status["latest"]["version"], version);
        assert_eq!(status["update_available"], false, "{version}");
    }
}

/// A no stops the requests and stops showing what an earlier check read.
#[tokio::test]
async fn a_no_stops_the_check_and_hides_what_was_read() {
    let (host, base_url) = Host::start().await;
    host.serve_version(&own_manifest(), NEWER);
    let instance = Instance::new(UpdateCheckPolicy::Ask, &base_url).await;
    instance.answer(true).await;
    assert!(instance.check().await);
    assert_eq!(instance.status().await["update_available"], true);

    let (code, answered) = instance.answer(false).await;
    assert_eq!(code, StatusCode::OK, "{answered}");
    assert_eq!(answered["decision"], false);
    assert_eq!(answered["enabled"], false);
    assert_eq!(answered["latest"], serde_json::Value::Null);
    assert_eq!(answered["update_available"], false);

    assert!(!instance.check().await);
    assert_eq!(host.requests(), 1, "nothing sent after the no");
}

/// `on` and `off` need no answer and refuse one with a 409.
#[tokio::test]
async fn the_environment_decides_under_on_and_off() {
    let (host, base_url) = Host::start().await;
    host.serve_version(&own_manifest(), NEWER);

    let on = Instance::new(UpdateCheckPolicy::On, &base_url).await;
    assert!(on.check().await, "on needs no answer");
    let status = on.status().await;
    assert_eq!(status["policy"], "on");
    assert_eq!(status["decision"], serde_json::Value::Null);
    assert_eq!(status["update_available"], true);
    assert_eq!(on.answer(false).await.0, StatusCode::CONFLICT);

    let off = Instance::new(UpdateCheckPolicy::Off, &base_url).await;
    assert_eq!(off.answer(true).await.0, StatusCode::CONFLICT);
    assert!(!off.check().await);
    let status = off.status().await;
    assert_eq!(status["policy"], "off");
    assert_eq!(status["enabled"], false);
    assert_eq!(host.requests(), 1, "only the instance that is on asked");
}

/// An account that is not an administrator can neither read nor answer.
#[tokio::test]
async fn a_listener_is_refused_both_routes() {
    let (_host, base_url) = Host::start().await;
    let instance = Instance::new(UpdateCheckPolicy::Ask, &base_url).await;
    let (code, _) = instance
        .call(Method::GET, &instance.listener_token, None)
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    let (code, _) = instance
        .call(
            Method::PUT,
            &instance.listener_token,
            Some(serde_json::json!({ "enabled": true })),
        )
        .await;
    assert_eq!(code, StatusCode::FORBIDDEN);
    assert_eq!(
        instance.status().await["decision"],
        serde_json::Value::Null,
        "the listener's yes was not recorded"
    );
}

/// Each kind of bad answer becomes its verdict; a good one clears it.
#[tokio::test]
async fn a_bad_answer_is_kept_as_a_verdict() {
    let (host, base_url) = Host::start().await;
    let instance = Instance::new(UpdateCheckPolicy::On, &base_url).await;
    let javascript = serde_json::json!({
        "version": NEWER,
        "tag": format!("v{NEWER}"),
        "published_at": "2026-11-06T06:53:33Z",
        "page": "javascript:alert(1)",
        "notes": null,
    })
    .to_string();
    let cases = [
        ("status", StatusCode::INTERNAL_SERVER_ERROR, "{}".to_owned()),
        ("invalid", StatusCode::OK, "not json".to_owned()),
        ("invalid", StatusCode::OK, javascript),
        ("unreadable", StatusCode::OK, "x".repeat(3 * 1024 * 1024)),
    ];
    for (verdict, status, body) in cases {
        host.serve(&own_manifest(), status, body);
        assert!(instance.check().await);
        let reported = instance.status().await;
        assert_eq!(reported["failure"], verdict);
        assert_eq!(reported["latest"], serde_json::Value::Null, "{verdict}");
        assert_eq!(reported["update_available"], false);
    }

    // A good answer clears the verdict; a later failure keeps what it read.
    host.serve_version(&own_manifest(), NEWER);
    assert!(instance.check().await);
    assert_eq!(instance.status().await["failure"], serde_json::Value::Null);
    host.serve(
        &own_manifest(),
        StatusCode::SERVICE_UNAVAILABLE,
        String::new(),
    );
    assert!(instance.check().await);
    let reported = instance.status().await;
    assert_eq!(reported["failure"], "status");
    assert_eq!(reported["latest"]["version"], NEWER);
}

/// A host that cannot be reached is a verdict, not an error.
#[tokio::test]
async fn an_unreachable_host_is_a_verdict() {
    // The test configuration's closed loopback port.
    let instance = Instance::new(UpdateCheckPolicy::On, "http://127.0.0.1:9").await;
    assert!(instance.check().await);
    assert_eq!(instance.status().await["failure"], "unreachable");
}

/// A host that never answers is given up on within the check's timeout.
#[tokio::test]
async fn a_host_that_never_answers_is_given_up_on() {
    let (host, base_url) = Host::start().await;
    host.serve_version(&own_manifest(), NEWER);
    host.stalled.store(true, Ordering::SeqCst);
    let instance = Instance::with_timeout(
        UpdateCheckPolicy::On,
        &base_url,
        std::time::Duration::from_millis(500),
    )
    .await;
    let started = std::time::Instant::now();
    assert!(instance.check().await);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "the check waited {:?}",
        started.elapsed()
    );
    assert_eq!(instance.status().await["failure"], "unreachable");
}

/// A yes given while the background task still waits out its first delay is
/// acted on at once, and only once: the wake that answers it must not leave a
/// second request queued behind the first.
#[tokio::test]
async fn a_yes_during_the_first_delay_checks_once_and_at_once() {
    let (host, base_url) = Host::start().await;
    host.serve_version(&own_manifest(), NEWER);
    let instance = Instance::new(UpdateCheckPolicy::Ask, &base_url).await;
    instance.state.services.spawn_update_checker();

    let (code, _) = instance.answer(true).await;
    assert_eq!(code, StatusCode::OK);
    // Well inside the five seconds the task first waits.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while host.requests() == 0 && std::time::Instant::now() < deadline {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(host.requests(), 1, "the yes was not acted on at once");

    // Past the first delay: nothing more, the wake was spent.
    tokio::time::sleep(std::time::Duration::from_secs(6)).await;
    assert_eq!(host.requests(), 1, "a second request followed the first");
}
