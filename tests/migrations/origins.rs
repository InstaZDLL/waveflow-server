//! Sessions and codes made before origins were recorded (RFC-031 decision 7).
//!
//! The server has long let an API token authorize a native session, and
//! nothing kept which sessions began that way. So the migration that adds
//! `origin` calls every row it finds `legacy`, never `password`, and a
//! `legacy` session keeps its rights without ever counting as a person
//! having signed in.

use super::*;
use tower::ServiceExt;
use waveflow_server::auth::security;
use waveflow_server::storage::database::CredentialKind;
use waveflow_server::storage::database::SessionOrigin;

/// The migration under test: everything at or after it was not released.
const ORIGIN: i64 = 20_261_129_000_000;

const DEVICE: &str = "6f1d1b6e-0f1a-4a3d-9c21-0000000000b1";

const SESSION: &str = "6f1d1b6e-0f1a-4a3d-9c21-0000000000b2";

const VERIFIER: &str = "H1r8mQ2xY7pL4vC0nB6zK9tW3sD5gJ8fA2eR7uI1oP4";

const REDIRECT: &str = "http://127.0.0.1:49152/callback";

async fn post(router: &axum::Router, uri: &str, body: serde_json::Value) -> serde_json::Value {
    let response = router
        .clone()
        .oneshot(
            axum::http::Request::post(uri)
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = http_body_util::BodyExt::collect(response.into_body())
        .await
        .unwrap()
        .to_bytes();
    assert_eq!(
        status,
        axum::http::StatusCode::OK,
        "{uri}: {}",
        String::from_utf8_lossy(&bytes)
    );
    serde_json::from_slice(&bytes).unwrap()
}

/// A session already open and a code issued but not yet redeemed, at the
/// newest released schema, both upgrade to `legacy`: the session keeps
/// working and refreshing, the code redeemed afterwards gives a `legacy`
/// session, and none of them counts as a person signing in. A sign-in made
/// after the upgrade is interactive.
/// What the database holds at the newest released schema before origins:
/// a session already open and a code issued but not yet redeemed. Returns
/// the schema's tag, the session's access and refresh tokens, and the code.
async fn seed_before_origins(config: &Config) -> (&'static str, String, String, String) {
    assert!(
        MIGRATOR.iter().any(|migration| migration.version == ORIGIN),
        "no migration has version {ORIGIN}"
    );
    let (tag, baseline) = RELEASED_SCHEMAS
        .into_iter()
        .filter(|(_, baseline)| *baseline < ORIGIN)
        .max_by_key(|(_, baseline)| *baseline)
        .expect("a released schema predates origins");

    let database = Database::open(config).await.expect("open the database");
    let mut connection = database.pool().acquire().await.expect("connection");
    connection
        .ensure_migrations_table(&MIGRATOR.table_name)
        .await
        .expect("migrations table");
    for migration in MIGRATOR
        .iter()
        .filter(|migration| migration.version <= baseline)
    {
        connection
            .apply(&MIGRATOR.table_name, migration)
            .await
            .unwrap_or_else(|error| {
                panic!("{tag}: migration {} failed: {error}", migration.version)
            });
    }
    seed_an_installation(&mut connection).await;

    // Far from expiring, so nothing below fails for the clock's reasons.
    let now = waveflow_server::auth::authentication::now_ms();
    let access = security::generate_token("wfa_");
    let refresh = security::generate_token("wfr_");
    let code = security::generate_token("wfc_");
    sqlx::query(
        "INSERT INTO device (id, user_id, name, created_at, last_seen_at) \
           VALUES (?, ?, 'Opened before the upgrade', ?, ?)",
    )
    .bind(DEVICE)
    .bind(ACCOUNT)
    .bind(now)
    .bind(now)
    .execute(&mut *connection)
    .await
    .expect("device");
    sqlx::query(
        "INSERT INTO session (id, user_id, device_id, access_token_hash, refresh_token_hash, \
                              access_expires_at, refresh_expires_at, created_at, last_used_at) \
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(SESSION)
    .bind(ACCOUNT)
    .bind(DEVICE)
    .bind(security::token_hash(&access).as_slice())
    .bind(security::token_hash(&refresh).as_slice())
    .bind(now + 3_600_000)
    .bind(now + 86_400_000)
    .bind(now)
    .bind(now)
    .execute(&mut *connection)
    .await
    .expect("session");
    sqlx::query(
        "INSERT INTO oauth_authorization (code_hash, user_id, client_id, redirect_uri, \
                                          code_challenge, device_name, created_at, expires_at) \
           VALUES (?, ?, 'com.waveflow.desktop', ?, ?, 'Consented before the upgrade', ?, ?)",
    )
    .bind(security::token_hash(&code).as_slice())
    .bind(ACCOUNT)
    .bind(REDIRECT)
    .bind(waveflow_server::auth::oauth::challenge_for(VERIFIER))
    .bind(now)
    .bind(now + 600_000)
    .execute(&mut *connection)
    .await
    .expect("authorization code");
    drop(connection);
    database.pool().close().await;
    drop(database);

    (tag, access, refresh, code)
}

#[tokio::test]
async fn what_predates_origins_keeps_working_as_legacy() {
    let temp = tempfile::tempdir().expect("temporary directory");
    let config = Config::for_data_dir(temp.path().join("data"));
    let (tag, access, refresh, code) = seed_before_origins(&config).await;

    let state = waveflow_server::initialize(&config)
        .await
        .unwrap_or_else(|error| panic!("{tag}: a populated database refused to boot: {error}"));
    let router = waveflow_server::app(&config, state.clone());
    let legacy = CredentialKind::Session(SessionOrigin::Legacy);

    // The session open before the upgrade still works, and is `legacy`.
    let open = state.auth.authenticate(&access).await.expect("still open");
    assert_eq!(open.credential, legacy, "{tag}");
    assert!(!open.credential.is_interactive(), "{tag}");

    // A refresh keeps it working, and keeps it `legacy`.
    let refreshed = post(
        &router,
        "/api/v2/auth/refresh",
        serde_json::json!({ "refresh_token": refresh }),
    )
    .await;
    let refreshed_access = refreshed["access_token"].as_str().unwrap().to_owned();
    let refreshed = state
        .auth
        .authenticate(&refreshed_access)
        .await
        .expect("refreshed");
    assert_eq!(refreshed.credential, legacy, "{tag}: a refresh upgraded it");

    // The code issued before the upgrade is redeemed after it, as a `legacy`
    // session: whoever consented, nobody recorded who.
    let redeemed = post(
        &router,
        "/api/v2/oauth/token",
        serde_json::json!({
            "code": code,
            "code_verifier": VERIFIER,
            "client_id": "com.waveflow.desktop",
            "redirect_uri": REDIRECT
        }),
    )
    .await;
    let redeemed = state
        .auth
        .authenticate(redeemed["access_token"].as_str().unwrap())
        .await
        .expect("redeemed");
    assert_eq!(
        redeemed.credential, legacy,
        "{tag}: the old code was upgraded"
    );

    // A `legacy` session's own consent stays `legacy` too.
    let consented = router
        .clone()
        .oneshot(
            axum::http::Request::post("/api/v2/oauth/authorize")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {refreshed_access}"))
                .body(axum::body::Body::from(
                    serde_json::json!({
                        "client_id": "com.waveflow.desktop",
                        "redirect_uri": REDIRECT,
                        "code_challenge": waveflow_server::auth::oauth::challenge_for(VERIFIER),
                        "code_challenge_method": "S256",
                        "device_name": "Consented by a legacy session"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(consented.status(), axum::http::StatusCode::OK, "{tag}");
    let origin: String = sqlx::query_scalar(
        "SELECT origin FROM oauth_authorization WHERE device_name = 'Consented by a legacy session'",
    )
    .fetch_one(state.db.pool())
    .await
    .unwrap();
    assert_eq!(origin, "legacy", "{tag}: a legacy consent was upgraded");

    // The person's next sign-in is a new session whose origin is known.
    let account: uuid::Uuid = ACCOUNT.parse().unwrap();
    let signed_in = state
        .auth
        .issue_session_for_account(
            account,
            "Signed in again",
            &[],
            SessionOrigin::Password,
            None,
            None,
        )
        .await
        .unwrap();
    let signed_in = state
        .auth
        .authenticate(&signed_in.access_token)
        .await
        .unwrap();
    assert!(signed_in.credential.is_interactive(), "{tag}");
}

/// The same database, booted straight into the provider-only mode: the
/// session open before the upgrade is revoked and the code is spent, since
/// neither was opened by the provider; later boots find nothing to revoke.
#[tokio::test]
async fn a_first_boot_in_the_provider_only_mode_ends_what_predates_it() {
    let temp = tempfile::tempdir().expect("temporary directory");
    let mut config = Config::for_data_dir(temp.path().join("data"));
    let (tag, access, refresh, code) = seed_before_origins(&config).await;
    config.public_url = Some("http://localhost:4533".into());
    // Never reached: the boot builds the client without asking the provider.
    config.oidc = Some(waveflow_server::config::OidcSettings {
        issuer: "http://127.0.0.1:9/".into(),
        client_id: "waveflow".into(),
        client_secret: uuid::Uuid::new_v4().to_string(),
        scopes: vec!["openid".into()],
        name: "IdP".into(),
        username_claim: "preferred_username".into(),
        groups_claim: "groups".into(),
        allowed_groups: Vec::new(),
        admin_group: None,
        auto_create: false,
        token_auth_method: waveflow_server::config::TokenAuthMethod::ClientSecretBasic,
        only: true,
        autostart: false,
        end_session: false,
        post_logout_redirect_uri: "http://localhost:4533/login".into(),
        redirect_uri: "http://localhost:4533/login/oidc".into(),
    });
    let state = waveflow_server::initialize(&config)
        .await
        .unwrap_or_else(|error| panic!("{tag}: a populated database refused to boot: {error}"));
    let router = waveflow_server::app(&config, state.clone());

    assert!(
        state.auth.authenticate(&access).await.is_err(),
        "{tag}: the session open before the upgrade survived the switch"
    );
    let refreshed = router
        .clone()
        .oneshot(json_post(
            "/api/v2/auth/refresh",
            serde_json::json!({ "refresh_token": refresh }),
        ))
        .await
        .unwrap();
    assert_eq!(
        refreshed.status(),
        axum::http::StatusCode::UNAUTHORIZED,
        "{tag}: its refresh token still works"
    );
    let redeemed = router
        .clone()
        .oneshot(json_post(
            "/api/v2/oauth/token",
            serde_json::json!({
                "code": code,
                "code_verifier": VERIFIER,
                "client_id": "com.waveflow.desktop",
                "redirect_uri": REDIRECT
            }),
        ))
        .await
        .unwrap();
    assert!(
        !redeemed.status().is_success(),
        "{tag}: the code consented to before the switch was cashed in after it"
    );
    state.db.pool().close().await;
    drop(state);

    // The next boot finds nothing left to end.
    let state = waveflow_server::initialize(&config).await.unwrap();
    let counts: Vec<String> = sqlx::query_scalar(
        "SELECT details_json FROM audit_event WHERE kind = 'oidc.only_enforced' ORDER BY id",
    )
    .fetch_all(state.db.pool())
    .await
    .unwrap();
    let counts: Vec<serde_json::Value> = counts
        .iter()
        .map(|details| serde_json::from_str(details).unwrap())
        .collect();
    assert_eq!(counts.len(), 2, "{tag}");
    assert_eq!(counts[0]["sessions_revoked"], 1, "{tag}");
    assert_eq!(counts[0]["codes_spent"], 1, "{tag}");
    assert_eq!(counts[1]["sessions_revoked"], 0, "{tag}");
    assert_eq!(counts[1]["codes_spent"], 0, "{tag}");
}

fn json_post(uri: &str, body: serde_json::Value) -> axum::http::Request<axum::body::Body> {
    axum::http::Request::post(uri)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body.to_string()))
        .unwrap()
}
