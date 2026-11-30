//! Linking an account to an identity, and unlinking it (RFC-031 decision 5):
//! by its owner, by an administrator's invitation, by a typed `sub`.

use clap::Parser;
use waveflow_server::storage::database::SessionOrigin;

use super::*;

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
        .issue_session_for_account(user, "Test device", &[], origin)
        .await
        .unwrap()
        .access_token
}

/// The owner's `start` for a link, from the settings page.
async fn start_link(harness: &Harness, bearer: Option<&str>) -> axum::response::Response {
    start_raw(
        harness,
        json!({ "purpose": "link", "device_name": "Test browser", "return_to": "/settings" }),
        bearer,
    )
    .await
}

/// `start` for whoever opened an invitation: no session, the invitation.
async fn start_invited(harness: &Harness, invitation: &str) -> axum::response::Response {
    start_raw(
        harness,
        json!({ "purpose": "link", "device_name": "Test browser", "invitation": invitation }),
        None,
    )
    .await
}

/// An invitation for `username`, as the administration page asks for it; its
/// secret, read from the address's fragment.
async fn invite(harness: &Harness, admin_token: &str, username: &str) -> String {
    let response = send_json(
        &harness.router,
        "POST",
        &format!("/api/v2/admin/users/{username}/oidc/invitation"),
        admin_token,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    let address = body["address"].as_str().unwrap();
    let (page, secret) = address.split_once('#').unwrap();
    assert_eq!(page, format!("{PUBLIC}/login/oidc/invitation"));
    assert!(body["expires_at"].as_i64().unwrap() > now_ms());
    secret.to_owned()
}

async fn linked_subject(state: &waveflow_server::AppState, user: Uuid) -> Option<String> {
    sqlx::query_scalar("SELECT subject FROM account_oidc_identity WHERE user_id = ?")
        .bind(user.to_string())
        .fetch_optional(state.db.pool())
        .await
        .unwrap()
}

async fn audits(state: &waveflow_server::AppState, kind: &str, user: Uuid) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM audit_event WHERE kind = ? AND subject_id = ?")
        .bind(kind)
        .bind(user.to_string())
        .fetch_one(state.db.pool())
        .await
        .unwrap()
}

/// The owner's unlink, with the password they typed.
async fn unlink(harness: &Harness, token: &str, password: &str) -> axum::response::Response {
    send_json(
        &harness.router,
        "DELETE",
        "/api/v2/account/oidc",
        token,
        Some(json!({ "password": password })),
    )
    .await
}

async fn invitations(state: &waveflow_server::AppState) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM account_oidc_invitation")
        .fetch_one(state.db.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn an_owner_links_their_account_and_then_signs_in_through_it() {
    let harness = harness(|_| {}).await;
    let carol = plain_account(&harness.state, "carol").await;
    let token = session(&harness.state, carol, SessionOrigin::Password).await;

    let started = started(&harness, start_link(&harness, Some(&token)).await).await;
    let response = vouch(&harness, &started, "subject-carol", "whatever", json!({})).await;
    assert_eq!(response.status(), StatusCode::OK);
    // No new session: the one the owner has stays.
    assert!(response.headers().get("set-cookie").is_none());
    let body = json_body(response).await;
    assert_eq!(body["linked"], true);
    assert_eq!(body["return_to"], format!("{PUBLIC}/settings"));
    assert!(body.get("access_token").is_none());
    assert_eq!(
        linked_subject(&harness.state, carol).await.as_deref(),
        Some("subject-carol")
    );
    assert_eq!(audits(&harness.state, "oidc.linked", carol).await, 1);

    // The identity now signs in to carol, whatever name it carries.
    let accounts_before = accounts(&harness.state).await;
    let response = sign_in(&harness, "subject-carol", "someone-else", json!({})).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(json_body(response).await["user"]["username"], "carol");
    assert_eq!(accounts(&harness.state).await, accounts_before);
}

#[tokio::test]
async fn only_a_person_signed_in_may_link() {
    let harness = harness(|_| {}).await;
    let (admin, api_token) = admin_with_api_token(&harness.state, "scripted").await;
    let (status, code) = code_of(start_link(&harness, Some(&api_token)).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "interactive_session_required")
    );
    for origin in [SessionOrigin::Delegated, SessionOrigin::Legacy] {
        let token = session(&harness.state, admin, origin).await;
        let (status, code) = code_of(start_link(&harness, Some(&token)).await).await;
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::FORBIDDEN, "interactive_session_required"),
            "{origin:?}"
        );
    }
    let (status, _) = code_of(start_link(&harness, None).await).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // A session the provider opened is a person signed in too.
    let token = session(&harness.state, admin, SessionOrigin::Oidc).await;
    assert_eq!(
        start_link(&harness, Some(&token)).await.status(),
        StatusCode::OK
    );
    assert_eq!(harness.provider.token_requests(), 0);
}

#[tokio::test]
async fn a_link_whose_session_ended_meanwhile_links_nothing() {
    let harness = harness(|_| {}).await;
    let carol = plain_account(&harness.state, "carol").await;
    let token = session(&harness.state, carol, SessionOrigin::Password).await;
    let started = started(&harness, start_link(&harness, Some(&token)).await).await;
    // Signed out while at the provider.
    sqlx::query("UPDATE session SET revoked_at = 1 WHERE user_id = ?")
        .bind(carol.to_string())
        .execute(harness.state.db.pool())
        .await
        .unwrap();
    let (status, code) =
        code_of(vouch(&harness, &started, "subject-carol", "carol", json!({})).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::BAD_REQUEST, "oidc_failed")
    );
    assert!(linked_subject(&harness.state, carol).await.is_none());
}

#[tokio::test]
async fn a_link_never_takes_an_identity_or_an_account_already_linked() {
    let harness = harness(|_| {}).await;
    assert_eq!(
        sign_in(&harness, "subject-dave", "dave", json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    let (dave, _) = account_named(&harness.state, "dave").await.unwrap();
    let carol = plain_account(&harness.state, "carol").await;
    let token = session(&harness.state, carol, SessionOrigin::Password).await;

    // Dave's identity is dave's.
    let first = started(&harness, start_link(&harness, Some(&token)).await).await;
    let (status, code) =
        code_of(vouch(&harness, &first, "subject-dave", "dave", json!({})).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::CONFLICT, "oidc_link_conflict")
    );
    assert!(linked_subject(&harness.state, carol).await.is_none());
    assert_eq!(
        linked_subject(&harness.state, dave.parse().unwrap())
            .await
            .as_deref(),
        Some("subject-dave")
    );

    // Linked once, carol is refused a second link before the provider.
    let second = started(&harness, start_link(&harness, Some(&token)).await).await;
    assert_eq!(
        vouch(&harness, &second, "subject-carol", "carol", json!({}))
            .await
            .status(),
        StatusCode::OK
    );
    let requests = harness.provider.token_requests();
    let (status, code) = code_of(start_link(&harness, Some(&token)).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::CONFLICT, "oidc_link_conflict")
    );
    assert_eq!(harness.provider.token_requests(), requests);
}

#[tokio::test]
async fn an_invitation_links_whoever_opens_it_and_signs_them_in_once() {
    let harness = harness(|_| {}).await;
    let (_, admin_token) = admin_with_api_token(&harness.state, "inviter").await;
    let erin = plain_account(&harness.state, "erin").await;
    let secret = invite(&harness, &admin_token, "erin").await;
    assert_eq!(
        audits(&harness.state, "oidc.invitation_issued", erin).await,
        1
    );

    let started = started(&harness, start_invited(&harness, &secret).await).await;
    let response = vouch(&harness, &started, "subject-erin", "not-erin", json!({})).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    assert_eq!(body["user"]["username"], "erin");
    assert!(body["access_token"].as_str().is_some());
    assert_eq!(
        linked_subject(&harness.state, erin).await.as_deref(),
        Some("subject-erin")
    );
    assert_eq!(invitations(&harness.state).await, 0);

    // Spent: it opens nothing, and sends nobody to the provider.
    let (status, code) = code_of(start_invited(&harness, &secret).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::BAD_REQUEST, "oidc_failed")
    );
}

#[tokio::test]
async fn a_newer_invitation_revokes_the_older_and_an_expired_one_opens_nothing() {
    let harness = harness(|_| {}).await;
    let (_, admin_token) = admin_with_api_token(&harness.state, "inviter").await;
    plain_account(&harness.state, "erin").await;
    let older = invite(&harness, &admin_token, "erin").await;
    let newer = invite(&harness, &admin_token, "erin").await;
    assert_eq!(invitations(&harness.state).await, 1);
    let (status, _) = code_of(start_invited(&harness, &older).await).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        start_invited(&harness, &newer).await.status(),
        StatusCode::OK
    );

    sqlx::query("UPDATE account_oidc_invitation SET expires_at = 1")
        .execute(harness.state.db.pool())
        .await
        .unwrap();
    let (status, _) = code_of(start_invited(&harness, &newer).await).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = code_of(start_invited(&harness, "an invented secret").await).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// Spent once the provider has answered for an identity, whatever the link
/// then does; left live when the provider answered nothing, so the person
/// retries from the same address.
#[tokio::test]
async fn an_invitation_is_spent_by_the_identity_that_comes_back() {
    let harness = harness(|_| {}).await;
    let (_, admin_token) = admin_with_api_token(&harness.state, "inviter").await;
    let erin = plain_account(&harness.state, "erin").await;
    sign_in(&harness, "subject-frank", "frank", json!({})).await;
    let secret = invite(&harness, &admin_token, "erin").await;

    // Declined at the provider: nothing came back, the invitation stays.
    let started_first = started(&harness, start_invited(&harness, &secret).await).await;
    let declined = json!({
        "flow": started_first.body["flow"],
        "binding": started_first.body["binding"],
        "state": started_first.body["state"],
        "error": "access_denied"
    });
    let (status, code) = code_of(complete_raw(&harness, declined).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "oidc_cancelled")
    );
    assert_eq!(invitations(&harness.state).await, 1);

    // Frank's identity came back: spent, though the link is refused.
    let started = started(&harness, start_invited(&harness, &secret).await).await;
    let (status, code) =
        code_of(vouch(&harness, &started, "subject-frank", "frank", json!({})).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::CONFLICT, "oidc_link_conflict")
    );
    assert_eq!(invitations(&harness.state).await, 0);
    assert!(linked_subject(&harness.state, erin).await.is_none());
}

#[tokio::test]
async fn an_invitation_is_spent_by_an_identity_the_groups_refuse() {
    let harness = harness(|settings| settings.allowed_groups = vec!["music".into()]).await;
    let (_, admin_token) = admin_with_api_token(&harness.state, "inviter").await;
    let erin = plain_account(&harness.state, "erin").await;
    let secret = invite(&harness, &admin_token, "erin").await;

    // An identity in none of the allowed groups came back: refused, and the
    // invitation is spent all the same, so no one else can try it.
    let started = started(&harness, start_invited(&harness, &secret).await).await;
    let refused = vouch(
        &harness,
        &started,
        "subject-stranger",
        "stranger",
        json!({"groups": ["video"]}),
    )
    .await;
    let (status, code) = code_of(refused).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "oidc_not_allowed")
    );
    assert_eq!(invitations(&harness.state).await, 0);
    assert!(linked_subject(&harness.state, erin).await.is_none());
    let (status, code) = code_of(start_invited(&harness, &secret).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::BAD_REQUEST, "oidc_failed")
    );
}

#[tokio::test]
async fn an_administrator_links_by_subject_and_unlinks() {
    let harness = harness(|_| {}).await;
    let (_, admin_token) = admin_with_api_token(&harness.state, "operator").await;
    let gina = plain_account(&harness.state, "gina").await;
    let put = |subject: &str| {
        send_json(
            &harness.router,
            "PUT",
            "/api/v2/admin/users/gina/oidc",
            &admin_token,
            Some(json!({ "subject": subject })),
        )
    };
    assert_eq!(put("subject-gina").await.status(), StatusCode::NO_CONTENT);
    assert_eq!(audits(&harness.state, "oidc.linked", gina).await, 1);
    let response = sign_in(&harness, "subject-gina", "not-gina", json!({})).await;
    assert_eq!(json_body(response).await["user"]["username"], "gina");

    // The code a link through the provider answers, not a bare `conflict`.
    let (status, code) = code_of(put("subject-other").await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::CONFLICT, "oidc_link_conflict")
    );
    for invalid in ["", "subject\nwith a line break"] {
        assert_eq!(
            put(invalid).await.status(),
            StatusCode::UNPROCESSABLE_ENTITY,
            "{invalid:?}"
        );
    }
    let missing = send_json(
        &harness.router,
        "PUT",
        "/api/v2/admin/users/nobody/oidc",
        &admin_token,
        Some(json!({ "subject": "subject-nobody" })),
    )
    .await;
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);

    let unlink = || {
        send_json(
            &harness.router,
            "DELETE",
            "/api/v2/admin/users/gina/oidc",
            &admin_token,
            None,
        )
    };
    assert_eq!(unlink().await.status(), StatusCode::NO_CONTENT);
    assert_eq!(audits(&harness.state, "oidc.unlinked", gina).await, 1);
    assert_eq!(unlink().await.status(), StatusCode::NOT_FOUND);
    // Unlinked, the identity is a stranger whose name is taken.
    let (status, code) = code_of(sign_in(&harness, "subject-gina", "gina", json!({})).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "oidc_account_unavailable")
    );
}

#[tokio::test]
async fn the_listing_says_who_is_linked_and_who_the_provider_created() {
    let harness = harness(|settings| settings.admin_group = Some("admins".into())).await;
    let (_, admin_token) = admin_with_api_token(&harness.state, "operator").await;
    sign_in(&harness, "subject-henry", "henry", json!({})).await;
    let users = json_body(
        send_json(
            &harness.router,
            "GET",
            "/api/v2/admin/users",
            &admin_token,
            None,
        )
        .await,
    )
    .await;
    let named = |name: &str| {
        users
            .as_array()
            .unwrap()
            .iter()
            .find(|user| user["username"] == name)
            .unwrap()
            .clone()
    };
    let henry = named("henry");
    assert_eq!(henry["oidc"]["subject"], "subject-henry");
    assert!(henry["oidc"]["last_sign_in_at"].as_i64().is_some());
    assert_eq!(henry["created_by_provider"], true);
    assert_eq!(henry["role_managed_by_provider"], true);
    let operator = named("operator");
    assert!(operator["oidc"].is_null());
    assert_eq!(operator["created_by_provider"], false);
    assert_eq!(operator["role_managed_by_provider"], false);
}

#[tokio::test]
async fn an_owner_unlinks_with_their_password_and_nothing_else() {
    let harness = harness(|_| {}).await;
    let (_, admin_token) = admin_with_api_token(&harness.state, "operator").await;
    // A password drawn for the test, never a literal.
    let password = Uuid::new_v4().to_string();
    let hash = waveflow_server::auth::security::hash_password(&password).unwrap();
    let ivy = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO account (id, username, password_hash, role, disabled, created_at, updated_at) \
         VALUES (?, 'ivy', ?, 'user', 0, 0, 0)",
    )
    .bind(ivy.to_string())
    .bind(&hash)
    .execute(harness.state.db.pool())
    .await
    .unwrap();
    let (token, _) = login_session(&harness.router, "ivy", &password).await;
    send_json(
        &harness.router,
        "PUT",
        "/api/v2/admin/users/ivy/oidc",
        &admin_token,
        Some(json!({ "subject": "subject-ivy" })),
    )
    .await;

    let status =
        json_body(send_json(&harness.router, "GET", "/api/v2/account/oidc", &token, None).await)
            .await;
    assert_eq!(status["provider"], "Mock IdP");
    assert_eq!(status["link"]["subject"], "subject-ivy");
    assert_eq!(status["created_by_provider"], false);

    // Not 401: the session is fine, and a 401 would send the client to
    // refresh it.
    let (status, code) = code_of(unlink(&harness, &token, &Uuid::new_v4().to_string()).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "password_incorrect")
    );
    assert!(linked_subject(&harness.state, ivy).await.is_some());

    // An API token of ivy's proves no person, whatever password it brings.
    let (_, ivy_token) = harness
        .state
        .services
        .create_api_token(
            admin_with_api_token(&harness.state, "minter").await.0,
            &[],
            "ivy",
            "script",
            &[],
        )
        .await
        .unwrap();
    let (status, code) = code_of(unlink(&harness, &ivy_token, &password).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "interactive_session_required")
    );

    assert_eq!(
        unlink(&harness, &token, &password).await.status(),
        StatusCode::NO_CONTENT
    );
    assert!(linked_subject(&harness.state, ivy).await.is_none());
    assert_eq!(audits(&harness.state, "oidc.unlinked", ivy).await, 1);
    assert_eq!(
        unlink(&harness, &token, &password).await.status(),
        StatusCode::NOT_FOUND
    );
}

/// An account the provider created has a password nobody knows: its owner
/// cannot remove the only way in it has.
#[tokio::test]
async fn an_account_the_provider_created_cannot_be_unlinked_by_its_owner() {
    let harness = harness(|_| {}).await;
    let response = sign_in(&harness, "subject-jack", "jack", json!({})).await;
    let token = json_body(response).await["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let (jack, _) = account_named(&harness.state, "jack").await.unwrap();
    // The client is told, so it offers no form the server would refuse.
    let own =
        json_body(send_json(&harness.router, "GET", "/api/v2/account/oidc", &token, None).await)
            .await;
    assert_eq!(own["created_by_provider"], true);
    let (status, code) = code_of(
        send_json(
            &harness.router,
            "DELETE",
            "/api/v2/account/oidc",
            &token,
            Some(json!({ "password": Uuid::new_v4().to_string() })),
        )
        .await,
    )
    .await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::FORBIDDEN, "password_incorrect")
    );
    assert!(linked_subject(&harness.state, jack.parse().unwrap())
        .await
        .is_some());
}

#[tokio::test]
async fn without_a_provider_the_link_routes_are_missing() {
    let provider = MockProvider::start().await;
    let harness = harness_with(None, provider, true).await;
    let (_, admin_token) = admin_with_api_token(&harness.state, "operator").await;
    plain_account(&harness.state, "gina").await;
    for (method, uri, body) in [
        ("GET", "/api/v2/account/oidc", None),
        (
            "DELETE",
            "/api/v2/account/oidc",
            Some(json!({ "password": "x" })),
        ),
        ("POST", "/api/v2/admin/users/gina/oidc/invitation", None),
        (
            "PUT",
            "/api/v2/admin/users/gina/oidc",
            Some(json!({ "subject": "s" })),
        ),
        ("DELETE", "/api/v2/admin/users/gina/oidc", None),
    ] {
        assert_eq!(
            send_json(&harness.router, method, uri, &admin_token, body)
                .await
                .status(),
            StatusCode::NOT_FOUND,
            "{method} {uri}"
        );
    }
}

/// The three commands an operator has on a host with no browser.
#[tokio::test]
async fn the_command_line_invites_links_and_unlinks() {
    let harness = harness(|_| {}).await;
    let (operator, _) = admin_with_api_token(&harness.state, "operator").await;
    let gina = plain_account(&harness.state, "gina").await;
    let run = |argv: &[&str]| {
        let mut full = vec!["waveflow-server", "account"];
        full.extend_from_slice(argv);
        let cli = waveflow_server::cli::Cli::try_parse_from(full).unwrap();
        waveflow_server::cli::execute(cli.command.unwrap(), &harness.state)
    };
    run(&["oidc-invite", "--actor", "operator", "--username", "gina"])
        .await
        .unwrap();
    let issued_by: Option<String> =
        sqlx::query_scalar("SELECT issued_by FROM account_oidc_invitation WHERE user_id = ?")
            .bind(gina.to_string())
            .fetch_optional(harness.state.db.pool())
            .await
            .unwrap();
    assert_eq!(issued_by, Some(operator.to_string()));

    run(&[
        "link-oidc",
        "--actor",
        "operator",
        "--username",
        "gina",
        "--subject",
        "subject-gina",
    ])
    .await
    .unwrap();
    assert_eq!(
        linked_subject(&harness.state, gina).await.as_deref(),
        Some("subject-gina")
    );
    // A second link is refused, and says why.
    let refused = run(&[
        "link-oidc",
        "--actor",
        "operator",
        "--username",
        "gina",
        "--subject",
        "subject-other",
    ])
    .await
    .unwrap_err();
    assert!(refused.to_string().contains("already linked"), "{refused}");

    // An actor that is not an administrator is refused while the link is
    // there, so the refusal is not that there was nothing to unlink.
    let refused = run(&["unlink-oidc", "--actor", "gina", "--username", "gina"])
        .await
        .unwrap_err();
    assert!(
        refused.to_string().contains("not an active administrator"),
        "{refused}"
    );
    assert_eq!(
        linked_subject(&harness.state, gina).await.as_deref(),
        Some("subject-gina")
    );

    run(&["unlink-oidc", "--actor", "operator", "--username", "gina"])
        .await
        .unwrap();
    assert!(linked_subject(&harness.state, gina).await.is_none());
}

/// Live at `start`, expired by the time the provider answers: nothing links.
#[tokio::test]
async fn an_invitation_that_expires_at_the_provider_links_nothing() {
    let harness = harness(|_| {}).await;
    let (_, admin_token) = admin_with_api_token(&harness.state, "inviter").await;
    let erin = plain_account(&harness.state, "erin").await;
    let secret = invite(&harness, &admin_token, "erin").await;
    let started = started(&harness, start_invited(&harness, &secret).await).await;
    sqlx::query("UPDATE account_oidc_invitation SET expires_at = 1")
        .execute(harness.state.db.pool())
        .await
        .unwrap();
    let (status, code) =
        code_of(vouch(&harness, &started, "subject-erin", "erin", json!({})).await).await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::BAD_REQUEST, "oidc_failed")
    );
    assert!(linked_subject(&harness.state, erin).await.is_none());
}

/// A link under an issuer the server no longer names opens nothing, and is
/// not shown as if it did.
#[tokio::test]
async fn a_link_under_another_issuer_is_no_link() {
    let harness = harness(|_| {}).await;
    let (_, admin_token) = admin_with_api_token(&harness.state, "operator").await;
    let gina = plain_account(&harness.state, "gina").await;
    sqlx::query(
        "INSERT INTO account_oidc_identity (issuer, subject, user_id, created_at) \
         VALUES ('https://old-idp.example.org', 'subject-gina', ?, 0)",
    )
    .bind(gina.to_string())
    .execute(harness.state.db.pool())
    .await
    .unwrap();
    let users = json_body(
        send_json(
            &harness.router,
            "GET",
            "/api/v2/admin/users",
            &admin_token,
            None,
        )
        .await,
    )
    .await;
    let listed = users
        .as_array()
        .unwrap()
        .iter()
        .find(|user| user["username"] == "gina")
        .unwrap()
        .clone();
    assert!(listed["oidc"].is_null());
    let token = session(&harness.state, gina, SessionOrigin::Password).await;
    let own =
        json_body(send_json(&harness.router, "GET", "/api/v2/account/oidc", &token, None).await)
            .await;
    assert!(own["link"].is_null());
    // And the account can be linked under the issuer configured now.
    assert_eq!(
        start_link(&harness, Some(&token)).await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn the_command_line_refuses_without_a_provider() {
    let provider = MockProvider::start().await;
    let harness = harness_with(None, provider, true).await;
    plain_account(&harness.state, "gina").await;
    for argv in [
        vec![
            "oidc-invite",
            "--actor",
            "first-admin",
            "--username",
            "gina",
        ],
        vec![
            "unlink-oidc",
            "--actor",
            "first-admin",
            "--username",
            "gina",
        ],
    ] {
        let mut full = vec!["waveflow-server", "account"];
        full.extend(argv);
        let cli = waveflow_server::cli::Cli::try_parse_from(full).unwrap();
        let refused = waveflow_server::cli::execute(cli.command.unwrap(), &harness.state)
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("WAVEFLOW_OIDC_ISSUER"),
            "{refused}"
        );
    }
}
