//! Signing in through an OpenID Connect provider (RFC-031), against a provider
//! run in-process.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;
use waveflow_server::auth::authentication::now_ms;
use waveflow_server::config::{OidcSettings, TokenAuthMethod};
use waveflow_server::storage::database::SessionOrigin;

#[allow(dead_code)]
#[path = "../support/mod.rs"]
mod support;
use support::*;

mod provider;
use provider::{Grant, MockProvider, CLIENT_ID, CLIENT_SECRET};

mod accounts;
mod end_session;
mod links;
mod only;
mod sign_in;
mod tokens;

/// The server's public address in these tests. Loopback, so `http` is allowed.
const PUBLIC: &str = "http://localhost:4533";

struct Harness {
    _temp: tempfile::TempDir,
    state: waveflow_server::AppState,
    router: axum::Router,
    provider: MockProvider,
}

/// A server whose provider is the mock, with one administrator already there,
/// so setup is done and auto-creation may create accounts.
async fn harness(configure: impl FnOnce(&mut OidcSettings)) -> Harness {
    let provider = MockProvider::start().await;
    let mut settings = settings_for(&provider);
    configure(&mut settings);
    harness_with(Some(settings), provider, true).await
}

/// The settings that point at `provider`, alongside a password.
fn settings_for(provider: &MockProvider) -> OidcSettings {
    OidcSettings {
        issuer: provider.issuer.clone(),
        client_id: CLIENT_ID.into(),
        client_secret: CLIENT_SECRET.into(),
        scopes: vec!["openid".into(), "profile".into()],
        name: "Mock IdP".into(),
        username_claim: "preferred_username".into(),
        groups_claim: "groups".into(),
        allowed_groups: Vec::new(),
        admin_group: None,
        auto_create: true,
        token_auth_method: TokenAuthMethod::ClientSecretBasic,
        only: false,
        autostart: false,
        end_session: false,
        post_logout_redirect_uri: format!("{PUBLIC}/login"),
        redirect_uri: format!("{PUBLIC}/login/oidc"),
    }
}

async fn harness_with(
    settings: Option<OidcSettings>,
    provider: MockProvider,
    seed_admin: bool,
) -> Harness {
    let temp = tempfile::tempdir().unwrap();
    let mut config = waveflow_server::Config::for_data_dir(temp.path().join("data"));
    config.public_url = Some(PUBLIC.into());
    config.oidc = settings;
    let state = waveflow_server::initialize(&config).await.unwrap();
    if seed_admin {
        admin_with_api_token(&state, "first-admin").await;
    }
    let router = waveflow_server::app(&config, state.clone());
    Harness {
        _temp: temp,
        state,
        router,
        provider,
    }
}

/// An ordinary account, inserted as a row with a hash nothing verifies.
async fn plain_account(state: &waveflow_server::AppState, username: &str) -> Uuid {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, ?, 'this-account-never-authenticates', 'user', 0, 0, 0)",
    )
    .bind(id.to_string())
    .bind(username)
    .execute(state.db.pool())
    .await
    .unwrap();
    id
}

/// A session for `user`, begun the way `origin` says.
async fn session(state: &waveflow_server::AppState, user: Uuid, origin: SessionOrigin) -> String {
    state
        .auth
        .issue_session_for_account(user, "Test device", &[], origin, None, None)
        .await
        .unwrap()
        .access_token
}

/// What `start` answered, and what the provider read from its address.
struct Started {
    body: Value,
    nonce: String,
    challenge: String,
}

fn browser(uri: &str, body: Value) -> Request<Body> {
    browser_as(uri, body, None)
}

/// A request from the server's own page, with the bearer of a session when
/// one is signed in.
fn browser_as(uri: &str, body: Value, bearer: Option<&str>) -> Request<Body> {
    let request = Request::post(uri)
        .header("content-type", "application/json")
        .header("origin", PUBLIC);
    let request = match bearer {
        Some(bearer) => request.header("authorization", format!("Bearer {bearer}")),
        None => request,
    };
    request.body(Body::from(body.to_string())).unwrap()
}

async fn start_with(harness: &Harness, return_to: Option<&str>) -> Started {
    let response = start_raw(
        harness,
        json!({ "purpose": "sign_in", "device_name": "Test browser", "return_to": return_to }),
        None,
    )
    .await;
    started(harness, response).await
}

async fn start_raw(
    harness: &Harness,
    body: Value,
    bearer: Option<&str>,
) -> axum::response::Response {
    harness
        .router
        .clone()
        .oneshot(browser_as("/api/v2/web/auth/oidc/start", body, bearer))
        .await
        .unwrap()
}

/// What a successful `start` answered, and what the provider read from it.
async fn started(harness: &Harness, response: axum::response::Response) -> Started {
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    let address = url::Url::parse(body["redirect_to"].as_str().unwrap()).unwrap();
    assert!(address
        .as_str()
        .starts_with(&format!("{}/authorize?", harness.provider.issuer)));
    let query: std::collections::HashMap<_, _> = address.query_pairs().into_owned().collect();
    assert_eq!(query["response_type"], "code");
    assert_eq!(query["client_id"], CLIENT_ID);
    assert_eq!(query["redirect_uri"], format!("{PUBLIC}/login/oidc"));
    assert_eq!(query["code_challenge_method"], "S256");
    assert_eq!(query["state"], body["state"].as_str().unwrap());
    Started {
        nonce: query["nonce"].clone(),
        challenge: query["code_challenge"].clone(),
        body,
    }
}

async fn start(harness: &Harness) -> Started {
    start_with(harness, None).await
}

/// The claims a well-behaved provider puts in an ID token.
fn claims(harness: &Harness, started: &Started, subject: &str, username: &str) -> Value {
    let now = now_ms() / 1_000;
    json!({
        "iss": harness.provider.issuer,
        "aud": CLIENT_ID,
        "sub": subject,
        "nonce": started.nonce,
        "iat": now,
        "exp": now + 300,
        "preferred_username": username
    })
}

/// Registers `code` at the provider for `id_token`, with a userinfo answer
/// naming the same subject.
fn issue(harness: &Harness, started: &Started, code: &str, id_token: String, userinfo: Value) {
    harness.provider.issue(
        code,
        Grant {
            challenge: started.challenge.clone(),
            id_token,
            access_token: format!("access-{code}"),
            userinfo,
        },
    );
}

/// The page's call, with the attempt `started` holds.
async fn complete(harness: &Harness, started: &Started, code: &str) -> axum::response::Response {
    complete_raw(
        harness,
        json!({
            "flow": started.body["flow"],
            "binding": started.body["binding"],
            "state": started.body["state"],
            "code": code
        }),
    )
    .await
}

async fn complete_raw(harness: &Harness, body: Value) -> axum::response::Response {
    harness
        .router
        .clone()
        .oneshot(browser("/api/v2/web/auth/oidc/complete", body))
        .await
        .unwrap()
}

/// A whole sign-in for `subject`, the provider behaving; the response.
async fn sign_in(
    harness: &Harness,
    subject: &str,
    username: &str,
    extra: Value,
) -> axum::response::Response {
    let started = start(harness).await;
    vouch(harness, &started, subject, username, extra).await
}

/// The provider answering `started` for `subject`, and the page completing.
async fn vouch(
    harness: &Harness,
    started: &Started,
    subject: &str,
    username: &str,
    extra: Value,
) -> axum::response::Response {
    let mut claims = claims(harness, started, subject, username);
    merge(&mut claims, &extra);
    let code = format!("code-{}", Uuid::new_v4());
    issue(
        harness,
        started,
        &code,
        harness.provider.id_token(&claims),
        json!({ "sub": subject }),
    );
    complete(harness, started, &code).await
}

fn merge(target: &mut Value, extra: &Value) {
    if let (Some(target), Some(extra)) = (target.as_object_mut(), extra.as_object()) {
        for (name, value) in extra {
            target.insert(name.clone(), value.clone());
        }
    }
}

async fn code_of(response: axum::response::Response) -> (StatusCode, String) {
    let status = response.status();
    let body = json_body(response).await;
    (status, body["code"].as_str().unwrap_or_default().to_owned())
}

async fn accounts(state: &waveflow_server::AppState) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM account")
        .fetch_one(state.db.pool())
        .await
        .unwrap()
}

async fn account_named(
    state: &waveflow_server::AppState,
    username: &str,
) -> Option<(String, String)> {
    sqlx::query_as("SELECT id, role FROM account WHERE username = ?")
        .bind(username)
        .fetch_optional(state.db.pool())
        .await
        .unwrap()
}
