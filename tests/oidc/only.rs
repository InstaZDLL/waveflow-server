//! The provider-only mode (RFC-031 decision 7): no password signs anyone in
//! or is set, the first administrator comes from the provider, every way in
//! that opens a new credential needs a session the provider opened, and the
//! boot ends what the provider did not open.

use super::*;

/// The desktop's consent, as the native flow sends it.
const CLIENT: &str = "com.waveflow.desktop";
const REDIRECT: &str = "http://127.0.0.1:49152/callback";

fn verifier() -> String {
    // 43 characters or more, drawn at run time.
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn consent(verifier: &str) -> Value {
    json!({
        "client_id": CLIENT,
        "redirect_uri": REDIRECT,
        "code_challenge": waveflow_server::auth::oauth::challenge_for(verifier),
        "code_challenge_method": "S256",
        "device_name": "WaveFlow Desktop"
    })
}

/// A server in the provider-only mode, its administrator `boss` made by the
/// provider (through the admin group), and boss's session from it.
async fn provider_only() -> (Harness, Uuid, String) {
    let harness = harness(|settings| {
        settings.only = true;
        settings.admin_group = Some("admins".into());
    })
    .await;
    let response = sign_in(
        &harness,
        "subject-boss",
        "boss",
        json!({"groups": ["admins"]}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let token = json_body(response).await["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let (boss, _) = account_named(&harness.state, "boss").await.unwrap();
    (harness, boss.parse().unwrap(), token)
}

#[tokio::test]
async fn no_password_signs_anyone_in_and_nothing_is_counted() {
    let (harness, _, _) = provider_only().await;
    let methods = harness
        .router
        .clone()
        .oneshot(
            Request::get("/api/v2/web/auth/methods")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let methods = json_body(methods).await;
    assert_eq!(methods["password"], false);
    assert_eq!(methods["oidc"]["name"], "Mock IdP");

    // Far past the limiter's allowance: had any of these been counted, the
    // last would be a 429.
    for _ in 0..30 {
        let body = json!({
            "username": "boss",
            "password": Uuid::new_v4().to_string(),
            "device_name": "Test browser"
        });
        for uri in ["/api/v2/auth/login", "/api/v2/web/auth/login"] {
            let (status, code) = code_of(
                harness
                    .router
                    .clone()
                    .oneshot(browser(uri, body.clone()))
                    .await
                    .unwrap(),
            )
            .await;
            assert_eq!(
                (status, code.as_str()),
                (StatusCode::FORBIDDEN, "password_sign_in_disabled"),
                "{uri}"
            );
        }
    }
}

#[tokio::test]
async fn the_password_setup_is_closed_even_with_the_right_token() {
    let provider = MockProvider::start().await;
    let mut settings = settings_for(&provider);
    settings.only = true;
    let harness = harness_with(Some(settings), provider, false).await;
    let token = setup_token(&harness);
    let response = harness
        .router
        .clone()
        .oneshot(browser(
            "/api/v2/setup",
            json!({
                "username": "first",
                "password": Uuid::new_v4().to_string(),
                "setup_token": token
            }),
        ))
        .await
        .unwrap();
    let (status, code) = code_of(response).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "password_sign_in_disabled")
    );
    assert_eq!(accounts(&harness.state).await, 0);
    assert!(
        harness.state.setup.is_open(),
        "the token still works for the provider"
    );
}

#[tokio::test]
async fn two_setups_through_the_provider_make_one_administrator_and_one_link() {
    let provider = MockProvider::start().await;
    let mut settings = settings_for(&provider);
    settings.only = true;
    let harness = harness_with(Some(settings), provider, false).await;
    let token = setup_token(&harness);

    // A wrong token sends nobody to the provider.
    let (status, code) = code_of(start_setup(&harness, &Uuid::new_v4().to_string()).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "setup_token_rejected")
    );

    // Two browsers, each with its own token-checked attempt, completing at once.
    let first = started(&harness, start_setup(&harness, &token).await).await;
    let second = started(&harness, start_setup(&harness, &token).await).await;
    let (one, two) = tokio::join!(
        vouch(&harness, &first, "subject-ada", "ada", json!({})),
        vouch(&harness, &second, "subject-bob", "bob", json!({})),
    );
    let mut outcomes = [code_of(one).await, code_of(two).await];
    outcomes.sort();
    assert_eq!(outcomes[0].0, StatusCode::OK, "{outcomes:?}");
    assert_eq!(
        (outcomes[1].0, outcomes[1].1.as_str()),
        (StatusCode::CONFLICT, "oidc_setup_closed")
    );
    assert_eq!(accounts(&harness.state).await, 1);
    let (role, links): (String, i64) = sqlx::query_as(
        "SELECT a.role, (SELECT COUNT(*) FROM account_oidc_identity) FROM account a",
    )
    .fetch_one(harness.state.db.pool())
    .await
    .unwrap();
    assert_eq!((role.as_str(), links), ("admin", 1));
    assert!(!harness.state.setup.is_open());

    // Closed: the token opens nothing any more.
    let (status, code) = code_of(start_setup(&harness, &token).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::CONFLICT, "oidc_setup_closed")
    );
}

/// The token was checked at `start`; `complete` asks the gate again, and a
/// gate closed meanwhile makes nothing, even with no account in the way.
#[tokio::test]
async fn a_setup_whose_gate_closed_meanwhile_makes_nothing() {
    let provider = MockProvider::start().await;
    let harness = harness_with(Some(settings_for(&provider)), provider, false).await;
    let token = setup_token(&harness);
    let started = started(&harness, start_setup(&harness, &token).await).await;
    harness.state.setup.close();
    let (status, code) =
        code_of(vouch(&harness, &started, "subject-ada", "ada", json!({})).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::CONFLICT, "oidc_setup_closed")
    );
    assert_eq!(accounts(&harness.state).await, 0);
}

#[tokio::test]
async fn alongside_the_setup_through_the_provider_races_the_password_one() {
    let provider = MockProvider::start().await;
    let harness = harness_with(Some(settings_for(&provider)), provider, false).await;
    let token = setup_token(&harness);
    let started = started(&harness, start_setup(&harness, &token).await).await;
    let response = vouch(&harness, &started, "subject-ada", "ada", json!({})).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json_body(response).await["user"]["role"], "admin");
    // The password setup comes second, and finds the instance set up.
    let response = harness
        .router
        .clone()
        .oneshot(browser(
            "/api/v2/setup",
            json!({
                "username": "late",
                "password": Uuid::new_v4().to_string(),
                "setup_token": token
            }),
        ))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(accounts(&harness.state).await, 1);
}

/// Each operation of decision 7's table, as one request from `bearer`.
async fn way_in(harness: &Harness, operation: &str, bearer: &str) -> axum::response::Response {
    let password = Uuid::new_v4().to_string();
    let (method, uri, body) = match operation {
        "consent" => (
            "POST",
            "/api/v2/oauth/authorize".to_owned(),
            Some(consent(&verifier())),
        ),
        "token for another" => (
            "POST",
            "/api/v2/admin/users/target/tokens".to_owned(),
            Some(json!({ "name": "script", "scopes": [] })),
        ),
        "own token" => (
            "POST",
            "/api/v2/api-tokens".to_owned(),
            Some(json!({ "name": "script", "scopes": [] })),
        ),
        "subsonic password for another" => (
            "PUT",
            "/api/v2/admin/users/boss/subsonic-credential".to_owned(),
            Some(json!({ "password": password })),
        ),
        "own subsonic password" => (
            "PUT",
            "/api/v2/subsonic-credential".to_owned(),
            Some(json!({ "password": password })),
        ),
        "subsonic password in an update" => (
            "PATCH",
            // Boss's own, which the line before sets: an update changes a
            // Subsonic password, it does not create one.
            "/api/v2/admin/users/boss".to_owned(),
            Some(json!({ "subsonic_password": password })),
        ),
        "new account" => (
            "POST",
            "/api/v2/admin/users".to_owned(),
            Some(json!({ "username": "newcomer", "role": "user" })),
        ),
        "invitation" => (
            "POST",
            "/api/v2/admin/users/target/oidc/invitation".to_owned(),
            None,
        ),
        "typed sub" => (
            "PUT",
            "/api/v2/admin/users/unlinked/oidc".to_owned(),
            Some(json!({ "subject": "subject-unlinked" })),
        ),
        other => panic!("no such operation: {other}"),
    };
    send_json(&harness.router, method, &uri, bearer, body).await
}

/// In the order the accepted pass needs: boss's own Subsonic password is set
/// before it is rotated.
const WAYS_IN: [&str; 9] = [
    "consent",
    "token for another",
    "own token",
    "subsonic password for another",
    "own subsonic password",
    "subsonic password in an update",
    "new account",
    "invitation",
    "typed sub",
];

#[tokio::test]
async fn every_way_in_needs_a_session_the_provider_opened() {
    let (harness, boss, from_provider) = provider_only().await;
    plain_account(&harness.state, "target").await;
    plain_account(&harness.state, "unlinked").await;
    // The administrator's other credentials: a token kept from before the
    // switch, a session born of a password, a delegated one.
    let (_record, kept_token) = harness
        .state
        .services
        .create_api_token(
            boss,
            waveflow_server::services::MintingCredential::OPERATOR,
            "boss",
            "kept from before",
            &[],
        )
        .await
        .unwrap();
    let from_password = session(&harness.state, boss, SessionOrigin::Password).await;
    let delegated = session(&harness.state, boss, SessionOrigin::Delegated).await;

    for operation in WAYS_IN {
        for (credential, bearer) in [
            ("an API token", &kept_token),
            ("a password session", &from_password),
            ("a delegated session", &delegated),
        ] {
            let (status, code) = code_of(way_in(&harness, operation, bearer).await).await;
            assert_eq!(
                (status, code.as_str()),
                (StatusCode::FORBIDDEN, "provider_sign_in_required"),
                "{operation}, from {credential}"
            );
        }
    }
    assert_eq!(accounts(&harness.state).await, 4, "nothing was created");

    for operation in WAYS_IN {
        let response = way_in(&harness, operation, &from_provider).await;
        assert!(
            response.status().is_success(),
            "{operation}: {}",
            response.status()
        );
    }
    assert_eq!(accounts(&harness.state).await, 5);
}

#[tokio::test]
async fn no_web_password_is_set_and_an_account_is_made_without_one() {
    let (harness, _, from_provider) = provider_only().await;
    plain_account(&harness.state, "target").await;
    let password = Uuid::new_v4().to_string();
    for (method, uri, body) in [
        (
            "PATCH",
            "/api/v2/admin/users/target",
            json!({ "web_password": password }),
        ),
        (
            "POST",
            "/api/v2/admin/users",
            json!({ "username": "newcomer", "web_password": password, "role": "user" }),
        ),
    ] {
        let (status, code) =
            code_of(send_json(&harness.router, method, uri, &from_provider, Some(body)).await)
                .await;
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::FORBIDDEN, "password_sign_in_disabled"),
            "{method} {uri}"
        );
    }

    // With the `sub`: created and linked in one go, and signed in through it.
    let response = send_json(
        &harness.router,
        "POST",
        "/api/v2/admin/users",
        &from_provider,
        Some(json!({ "username": "newcomer", "oidc_subject": "subject-newcomer", "role": "user" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let created = json_body(response).await;
    assert_eq!(created["oidc"]["subject"], "subject-newcomer");
    // No password its owner knows: said as such, so no view offers an unlink
    // by password, or calls one safe.
    assert_eq!(created["created_by_provider"], true);
    let response = sign_in(&harness, "subject-newcomer", "whatever", json!({})).await;
    assert_eq!(json_body(response).await["user"]["username"], "newcomer");

    // A `sub` another account holds creates no account either.
    let response = send_json(
        &harness.router,
        "POST",
        "/api/v2/admin/users",
        &from_provider,
        Some(json!({ "username": "second", "oidc_subject": "subject-newcomer", "role": "user" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert!(account_named(&harness.state, "second").await.is_none());
}

#[tokio::test]
async fn what_is_not_a_new_way_in_stays_open_to_a_kept_token() {
    let (harness, boss, _) = provider_only().await;
    plain_account(&harness.state, "target").await;
    plain_account(&harness.state, "leaving").await;
    let (record, kept_token) = harness
        .state
        .services
        .create_api_token(
            boss,
            waveflow_server::services::MintingCredential::OPERATOR,
            "boss",
            "kept from before",
            &[],
        )
        .await
        .unwrap();
    let role = send_json(
        &harness.router,
        "PATCH",
        "/api/v2/admin/users/target",
        &kept_token,
        Some(json!({ "role": "admin", "disabled": true })),
    )
    .await;
    assert_eq!(role.status(), StatusCode::OK);
    let deleted = send_json(
        &harness.router,
        "DELETE",
        "/api/v2/admin/users/leaving",
        &kept_token,
        None,
    )
    .await;
    assert_eq!(deleted.status(), StatusCode::NO_CONTENT);
    let revoked = send_json(
        &harness.router,
        "DELETE",
        &format!("/api/v2/api-tokens/{}", record.id),
        &kept_token,
        None,
    )
    .await;
    assert_eq!(revoked.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn subsonic_cannot_open_a_way_in() {
    let (harness, _, _) = provider_only().await;
    plain_account(&harness.state, "target").await;
    let (operator, _) = admin_with_api_token(&harness.state, "operator").await;
    let api_key = harness
        .state
        .services
        .set_subsonic_credential(operator, "operator", &Uuid::new_v4().to_string())
        .await
        .unwrap();
    let password = Uuid::new_v4().simple().to_string();
    for (method, extra) in [
        (
            "createUser",
            format!("&username=newcomer&password={password}&email=n%40example.org"),
        ),
        (
            "updateUser",
            format!("&username=target&password={password}"),
        ),
        (
            "changePassword",
            format!("&username=target&password={password}"),
        ),
    ] {
        let body = subsonic_json(&harness.router, method, &api_key, &extra).await;
        assert_eq!(
            body["subsonic-response"]["error"]["code"], 50,
            "{method}: {body}"
        );
    }
    // What sets no password still works.
    let body = subsonic_json(
        &harness.router,
        "updateUser",
        &api_key,
        "&username=target&adminRole=true",
    )
    .await;
    assert_eq!(body["subsonic-response"]["status"], "ok", "{body}");
    assert!(account_named(&harness.state, "newcomer").await.is_none());
}

#[tokio::test]
async fn the_boot_ends_what_the_provider_did_not_open() {
    let provider = MockProvider::start().await;
    let settings = settings_for(&provider);
    let temp = tempfile::tempdir().unwrap();
    let mut config = waveflow_server::Config::for_data_dir(temp.path().join("data"));
    config.public_url = Some(PUBLIC.into());
    config.oidc = Some(settings);
    let state = waveflow_server::initialize(&config).await.unwrap();
    let (admin, _) = admin_with_api_token(&state, "first-admin").await;
    let user = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, 'carol', 'this-account-never-authenticates', 'user', 0, 0, 0)",
    )
    .bind(user.to_string())
    .execute(state.db.pool())
    .await
    .unwrap();
    let mut sessions = Vec::new();
    for origin in [
        SessionOrigin::Password,
        SessionOrigin::Delegated,
        SessionOrigin::Legacy,
        SessionOrigin::Oidc,
    ] {
        sessions.push((origin, session(&state, user, origin).await));
    }
    // Two consents, one from a password session and one from the provider's,
    // neither cashed in yet.
    let router = waveflow_server::app(&config, state.clone());
    let mut codes = Vec::new();
    for (origin, bearer) in [&sessions[0], &sessions[3]] {
        let verifier = verifier();
        let response = send_json(
            &router,
            "POST",
            "/api/v2/oauth/authorize",
            bearer,
            Some(consent(&verifier)),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let redirect = json_body(response).await["redirect_to"]
            .as_str()
            .unwrap()
            .to_owned();
        let url = url::Url::parse(&redirect).unwrap();
        let code = url
            .query_pairs()
            .find(|(key, _)| key == "code")
            .unwrap()
            .1
            .into_owned();
        codes.push((*origin, code, verifier));
    }
    let (token_record, kept_token) = state
        .services
        .create_api_token(
            admin,
            waveflow_server::services::MintingCredential::OPERATOR,
            "first-admin",
            "kept",
            &["read".to_owned()],
        )
        .await
        .unwrap();
    state.db.pool().close().await;
    drop(state);

    let mut config = config;
    config.oidc.as_mut().unwrap().only = true;
    let state = waveflow_server::initialize(&config).await.unwrap();
    let router = waveflow_server::app(&config, state.clone());
    for (origin, bearer) in &sessions {
        let status = send_json(&router, "GET", "/api/v2/favorites", bearer, None)
            .await
            .status();
        let expected = if *origin == SessionOrigin::Oidc {
            StatusCode::OK
        } else {
            StatusCode::UNAUTHORIZED
        };
        assert_eq!(status, expected, "a {origin:?} session");
    }
    for (origin, code, verifier) in &codes {
        let response = router
            .clone()
            .oneshot(json_request(
                "/api/v2/oauth/token",
                json!({
                    "code": code,
                    "code_verifier": verifier,
                    "client_id": CLIENT,
                    "redirect_uri": REDIRECT
                }),
            ))
            .await
            .unwrap();
        assert_eq!(
            response.status().is_success(),
            *origin == SessionOrigin::Oidc,
            "a code consented to by a {origin:?} session"
        );
    }
    // The token survives, with its scopes and its expiry.
    let tokens = state
        .services
        .api_tokens(admin, "first-admin")
        .await
        .unwrap();
    let kept = tokens
        .iter()
        .find(|token| token.id == token_record.id)
        .unwrap();
    assert_eq!(kept.scopes, ["read"]);
    assert_eq!(kept.revoked_at, None);
    assert_eq!(
        send_json(&router, "GET", "/api/v2/favorites", &kept_token, None)
            .await
            .status(),
        StatusCode::OK
    );
    let details: String = sqlx::query_scalar(
        "SELECT details_json FROM audit_event WHERE kind = 'oidc.only_enforced'",
    )
    .fetch_one(state.db.pool())
    .await
    .unwrap();
    let details: Value = serde_json::from_str(&details).unwrap();
    assert_eq!(details["sessions_revoked"], 3);
    assert_eq!(details["codes_spent"], 1);
    state.db.pool().close().await;
    drop(temp);
}

/// `start` for a setup through the provider, with `token`.
async fn start_setup(harness: &Harness, token: &str) -> axum::response::Response {
    start_raw(
        harness,
        json!({ "purpose": "setup", "device_name": "Test browser", "setup_token": token }),
        None,
    )
    .await
}

/// The setup token this server drew into its data directory.
fn setup_token(harness: &Harness) -> String {
    std::fs::read_to_string(harness._temp.path().join("data").join("setup-token"))
        .unwrap()
        .trim()
        .to_owned()
}

/// `WAVEFLOW_OIDC_AUTOSTART` is announced only where it can act: with
/// passwords off. Beside a password form it reads `false`, whatever the
/// setting, so a client never has to combine the two fields itself.
#[tokio::test]
async fn autostart_is_announced_only_with_passwords_off() {
    for (only, autostart, announced) in [
        (true, true, true),
        (true, false, false),
        (false, true, false),
    ] {
        let harness = harness(|settings| {
            settings.only = only;
            settings.autostart = autostart;
        })
        .await;
        let methods = harness
            .router
            .clone()
            .oneshot(
                Request::get("/api/v2/web/auth/methods")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let methods = json_body(methods).await;
        assert_eq!(methods["password"], !only, "only={only}");
        assert_eq!(
            methods["autostart"], announced,
            "only={only} autostart={autostart}"
        );
    }
}
