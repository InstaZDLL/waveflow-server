//! What an API token authorized ends with it: the devices it paired, the
//! tokens it minted, and theirs in turn.

use super::*;

const VERIFIER: &str = "Q7wE2rT9yU4iO1pA6sD3fG8hJ5kL0zX2cV7bN4mQ9wE";
const REDIRECT_URI: &str = "http://127.0.0.1:49153/callback";

/// An account that only ever signs in through its tokens, and one token of
/// its own, unbounded.
async fn account_with_token(
    state: &waveflow_server::AppState,
    username: &str,
    expires_at: Option<i64>,
    role: AccountRole,
) -> (Uuid, Uuid, String) {
    let user = state
        .db
        .create_account(username, "unused", role, now_ms())
        .await
        .unwrap();
    let (id, secret) = mint(state, user, expires_at).await;
    (user, id, secret)
}

/// A token of `user` that no other credential authorized.
async fn mint(
    state: &waveflow_server::AppState,
    user: Uuid,
    expires_at: Option<i64>,
) -> (Uuid, String) {
    let secret = security::generate_token("wfapi_");
    let record = state
        .db
        .create_api_token(
            waveflow_server::storage::database::NewApiToken {
                actor_id: user,
                user_id: user,
                name: "Agent",
                token_hash: &security::token_hash(&secret),
                scopes: &[],
                expires_at,
                authorizing_token_id: None,
            },
            now_ms(),
        )
        .await
        .unwrap()
        .expect("no lineage to refuse it");
    (record.id, secret)
}

/// The consent `bearer` gives a native client: the code, not yet redeemed.
async fn consent(router: &axum::Router, bearer: &str, device: &str) -> String {
    let consent = router
        .clone()
        .oneshot(
            Request::post("/api/v2/oauth/authorize")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {bearer}"))
                .body(Body::from(
                    serde_json::json!({
                        "client_id": "com.waveflow.desktop",
                        "redirect_uri": REDIRECT_URI,
                        "code_challenge": waveflow_server::auth::oauth::challenge_for(VERIFIER),
                        "code_challenge_method": "S256",
                        "device_name": device
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(consent.status(), StatusCode::OK);
    code_from(json_body(consent).await["redirect_to"].as_str().unwrap())
}

async fn redeem(router: &axum::Router, code: &str) -> axum::response::Response {
    router
        .clone()
        .oneshot(json_request(
            "/api/v2/oauth/token",
            serde_json::json!({
                "code": code,
                "code_verifier": VERIFIER,
                "client_id": "com.waveflow.desktop",
                "redirect_uri": REDIRECT_URI
            }),
        ))
        .await
        .unwrap()
}

/// Pairs a device on `bearer`'s consent and answers the session it got.
async fn pair(router: &axum::Router, bearer: &str, device: &str) -> serde_json::Value {
    let code = consent(router, bearer, device).await;
    let session = redeem(router, &code).await;
    assert_eq!(session.status(), StatusCode::OK);
    json_body(session).await
}

async fn mint_over_http(router: &axum::Router, bearer: &str, path: &str) -> serde_json::Value {
    let minted = router
        .clone()
        .oneshot(
            Request::post(path)
                .header("authorization", format!("Bearer {bearer}"))
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({"name": "minted", "scopes": []}).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(minted.status(), StatusCode::CREATED);
    json_body(minted).await
}

async fn status_of(router: &axum::Router, bearer: &str) -> StatusCode {
    router
        .clone()
        .oneshot(
            Request::get("/api/v2/api-tokens")
                .header("authorization", format!("Bearer {bearer}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
        .status()
}

fn text(value: &serde_json::Value, field: &str) -> String {
    value[field].as_str().expect("a string field").to_owned()
}

/// Revoking a token ends every credential it authorized, however far down:
/// the device it paired, that device's refresh, the token that device minted,
/// the device that token paired, and a consent it gave that was not yet
/// redeemed. A token of the same account it did not authorize, and a session
/// a person opened, are untouched.
#[tokio::test]
async fn revoking_a_token_ends_what_it_authorized() {
    let (_temp, config, state) = test_app().await;
    let (user, parent_id, parent) =
        account_with_token(&state, "lineage-user", None, AccountRole::User).await;
    let (_, bystander) = mint(&state, user, None).await;
    let person = state
        .auth
        .issue_session_for_account(
            user,
            "Signed in",
            &[],
            waveflow_server::storage::database::SessionOrigin::Password,
            None,
            None,
        )
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());

    let paired = pair(&router, &parent, "Paired by the token").await;
    let paired_access = text(&paired, "access_token");
    let minted = mint_over_http(&router, &paired_access, "/api/v2/api-tokens").await;
    let minted_secret = text(&minted, "secret");
    let grandchild = pair(&router, &minted_secret, "Paired by the minted token").await;
    let pending = consent(&router, &parent, "Never redeemed").await;
    for credential in [
        &paired_access,
        &minted_secret,
        &text(&grandchild, "access_token"),
    ] {
        assert_eq!(status_of(&router, credential).await, StatusCode::OK);
    }

    // Revoked through the account's own route, by its other token.
    let revoked = router
        .clone()
        .oneshot(
            Request::delete(format!("/api/v2/api-tokens/{parent_id}"))
                .header("authorization", format!("Bearer {bystander}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revoked.status(), StatusCode::NO_CONTENT);

    for credential in [
        &parent,
        &paired_access,
        &minted_secret,
        &text(&grandchild, "access_token"),
    ] {
        assert_eq!(
            status_of(&router, credential).await,
            StatusCode::UNAUTHORIZED
        );
    }
    for session in [&paired, &grandchild] {
        let refresh = router
            .clone()
            .oneshot(json_request(
                "/api/v2/auth/refresh",
                serde_json::json!({"refresh_token": session["refresh_token"]}),
            ))
            .await
            .unwrap();
        assert_eq!(refresh.status(), StatusCode::UNAUTHORIZED);
    }
    // Spent by the revocation itself, not only refused at redemption by the
    // session's own check, which would still have recorded a device first.
    let spent: Option<i64> =
        sqlx::query_scalar("SELECT redeemed_at FROM oauth_authorization WHERE code_hash = ?")
            .bind(security::token_hash(&pending).as_slice())
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    assert!(spent.is_some(), "the unredeemed consent was left open");
    assert_eq!(
        redeem(&router, &pending).await.status(),
        StatusCode::UNAUTHORIZED
    );

    assert_eq!(status_of(&router, &bystander).await, StatusCode::OK);
    assert_eq!(
        status_of(&router, &person.access_token).await,
        StatusCode::OK
    );
}

/// The insert checks the lineage itself, under the writer gate the revocation
/// takes: a credential authenticated before the revocation and writing after
/// it is refused, rather than slipping a session or a token past it.
#[tokio::test]
async fn a_revoked_token_cannot_be_named_as_a_parent_afterwards() {
    let (_temp, _config, state) = test_app().await;
    let (user, parent_id, parent) =
        account_with_token(&state, "late-writer", None, AccountRole::User).await;
    assert!(state
        .db
        .revoke_api_token_by_hash(&security::token_hash(&parent), now_ms())
        .await
        .unwrap());

    let session = state
        .auth
        .issue_session_for_account(
            user,
            "Too late",
            &[],
            waveflow_server::storage::database::SessionOrigin::Delegated,
            None,
            Some(parent_id),
        )
        .await;
    assert!(session.is_err(), "a session descended from a revoked token");

    let token = state
        .db
        .create_api_token(
            waveflow_server::storage::database::NewApiToken {
                actor_id: user,
                user_id: user,
                name: "Too late",
                token_hash: &security::token_hash(&security::generate_token("wfapi_")),
                scopes: &[],
                expires_at: None,
                authorizing_token_id: Some(parent_id),
            },
            now_ms(),
        )
        .await
        .unwrap();
    assert!(token.is_none(), "a token descended from a revoked token");
}

/// The administration route bounds the token it mints by the caller's
/// deadline, as the account's own route does: an administrator signed in with
/// a token expiring soon cannot name their own account there and walk out with
/// one that never expires. And it records the lineage, so revoking the
/// caller's token ends that one too.
#[tokio::test]
async fn the_administration_route_hands_on_the_callers_deadline_and_lineage() {
    let (_temp, config, state) = test_app().await;
    let deadline = now_ms() + 300_000;
    let (_, _, admin_token) =
        account_with_token(&state, "expiring-admin", Some(deadline), AccountRole::Admin).await;
    let router = waveflow_server::app(&config, state.clone());

    let minted = mint_over_http(
        &router,
        &admin_token,
        "/api/v2/admin/users/expiring-admin/tokens",
    )
    .await;
    assert_eq!(minted["expires_at"], serde_json::json!(deadline));

    assert!(state
        .db
        .revoke_api_token_by_hash(&security::token_hash(&admin_token), now_ms())
        .await
        .unwrap());
    assert_eq!(
        status_of(&router, &text(&minted, "secret")).await,
        StatusCode::UNAUTHORIZED
    );
}

/// A consent recorded under a token already revoked is refused too: the
/// revocation spent the codes it found, and one written after it would be
/// handed to a client that could never redeem it.
#[tokio::test]
async fn a_consent_under_a_revoked_token_is_not_recorded() {
    let (_temp, _config, state) = test_app().await;
    let (user, parent_id, parent) =
        account_with_token(&state, "late-consent", None, AccountRole::User).await;
    assert!(state
        .db
        .revoke_api_token_by_hash(&security::token_hash(&parent), now_ms())
        .await
        .unwrap());
    let now = now_ms();
    let recorded = state
        .db
        .create_authorization(waveflow_server::storage::database::NewAuthorization {
            code_hash: security::token_hash(&security::generate_token("wfc_")),
            user_id: user,
            client_id: "com.waveflow.desktop",
            redirect_uri: REDIRECT_URI,
            code_challenge: &waveflow_server::auth::oauth::challenge_for(VERIFIER),
            device_name: "Too late",
            now_ms: now,
            expires_at: now + 60_000,
            credential_expires_at: None,
            scopes: &[],
            origin: waveflow_server::storage::database::SessionOrigin::Delegated,
            authorizing_token_id: Some(parent_id),
        })
        .await
        .unwrap();
    assert!(!recorded, "a consent descended from a revoked token");
}

/// Revoking a token in the middle of a lineage ends what descends from it and
/// nothing above it: the token it was minted from goes on working.
#[tokio::test]
async fn revoking_a_minted_token_spares_the_one_it_came_from() {
    let (_temp, config, state) = test_app().await;
    let (_, _, root) = account_with_token(&state, "middle-user", None, AccountRole::User).await;
    let router = waveflow_server::app(&config, state.clone());
    let middle = mint_over_http(&router, &root, "/api/v2/api-tokens").await;
    let leaf = mint_over_http(&router, &text(&middle, "secret"), "/api/v2/api-tokens").await;

    let revoked = router
        .clone()
        .oneshot(
            Request::delete(format!("/api/v2/api-tokens/{}", text(&middle, "id")))
                .header("authorization", format!("Bearer {root}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revoked.status(), StatusCode::NO_CONTENT);

    assert_eq!(
        status_of(&router, &text(&leaf, "secret")).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(status_of(&router, &root).await, StatusCode::OK);
}

/// Deleting an administrator's account ends the tokens their own tokens
/// minted for other accounts. Those belong to the other account and survive
/// the cascade, but the credential that authorized them is gone.
#[tokio::test]
async fn deleting_an_account_ends_what_its_tokens_minted_elsewhere() {
    let (_temp, config, state) = test_app().await;
    let (_, _, departing) =
        account_with_token(&state, "departing-admin", None, AccountRole::Admin).await;
    let (remaining, _, _) =
        account_with_token(&state, "remaining-admin", None, AccountRole::Admin).await;
    state
        .db
        .create_account("service-account", "unused", AccountRole::User, now_ms())
        .await
        .unwrap();
    let router = waveflow_server::app(&config, state.clone());
    let provisioned = mint_over_http(
        &router,
        &departing,
        "/api/v2/admin/users/service-account/tokens",
    )
    .await;
    let provisioned = text(&provisioned, "secret");
    assert_eq!(status_of(&router, &provisioned).await, StatusCode::OK);

    state
        .services
        .delete_user(remaining, "departing-admin")
        .await
        .unwrap();
    assert_eq!(
        status_of(&router, &provisioned).await,
        StatusCode::UNAUTHORIZED
    );
}
