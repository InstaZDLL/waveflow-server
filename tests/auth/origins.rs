//! How a session began, and how that travels (RFC-031 decision 7).
//!
//! A session is `password` or `oidc` when a person signed in, `delegated` when
//! an API token authorized it. The origin is recorded on the grant a consent
//! makes, inherited by the session redeemed from it, and kept by a refresh, so
//! a session is never more interactive than what made it.

use super::*;
use waveflow_server::storage::database::CredentialKind;
use waveflow_server::storage::database::SessionOrigin;

const VERIFIER: &str = "H1r8mQ2xY7pL4vC0nB6zK9tW3sD5gJ8fA2eR7uI1oP4";
const REDIRECT: &str = "http://127.0.0.1:49152/callback";

/// Consents with `bearer`, redeems the code, and returns the native session.
async fn pair_a_device(router: &axum::Router, bearer: &str, device: &str) -> serde_json::Value {
    let granted = router
        .clone()
        .oneshot(
            Request::post("/api/v2/oauth/authorize")
                .header("content-type", "application/json")
                .header("authorization", format!("Bearer {bearer}"))
                .body(Body::from(
                    serde_json::json!({
                        "client_id": "com.waveflow.desktop",
                        "redirect_uri": REDIRECT,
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
    assert_eq!(granted.status(), StatusCode::OK, "{device}: consent");
    let code = code_from(json_body(granted).await["redirect_to"].as_str().unwrap());
    let exchanged = router
        .clone()
        .oneshot(json_request(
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
    assert_eq!(exchanged.status(), StatusCode::OK, "{device}: exchange");
    json_body(exchanged).await
}

/// The origin stored on the session an access token belongs to.
pub(super) async fn stored_origin(state: &waveflow_server::AppState, access: &str) -> String {
    sqlx::query_scalar("SELECT origin FROM session WHERE access_token_hash = ?")
        .bind(security::token_hash(access).as_slice())
        .fetch_one(state.db.pool())
        .await
        .unwrap()
}

async fn credential_of(state: &waveflow_server::AppState, access: &str) -> CredentialKind {
    state.auth.authenticate(access).await.unwrap().credential
}

#[tokio::test]
async fn a_consent_hands_its_origin_to_the_session_it_makes() {
    let (_temp, config, state) = test_app().await;
    let (account, api_token) = admin_with_api_token(&state, "origin-owner").await;
    let router = waveflow_server::app(&config, state.clone());

    // An API token is never a person: what it authorizes is delegated.
    assert_eq!(
        credential_of(&state, &api_token).await,
        CredentialKind::ApiToken
    );
    let delegated = pair_a_device(&router, &api_token, "Paired by a token").await;
    let delegated_access = delegated["access_token"].as_str().unwrap().to_owned();
    assert_eq!(stored_origin(&state, &delegated_access).await, "delegated");
    let credential = credential_of(&state, &delegated_access).await;
    assert_eq!(
        credential,
        CredentialKind::Session(SessionOrigin::Delegated)
    );
    assert!(!credential.is_interactive());

    // A delegated session's own consent is delegated in turn: no hop upgrades.
    let second = pair_a_device(&router, &delegated_access, "Paired by a delegated session").await;
    let second_access = second["access_token"].as_str().unwrap();
    assert_eq!(stored_origin(&state, second_access).await, "delegated");

    // A refresh rotates the same row, so it keeps the origin.
    let refreshed = router
        .clone()
        .oneshot(json_request(
            "/api/v2/auth/refresh",
            serde_json::json!({ "refresh_token": delegated["refresh_token"] }),
        ))
        .await
        .unwrap();
    assert_eq!(refreshed.status(), StatusCode::OK);
    let refreshed_access = json_body(refreshed).await["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(stored_origin(&state, &refreshed_access).await, "delegated");
    assert_eq!(
        credential_of(&state, &refreshed_access).await,
        CredentialKind::Session(SessionOrigin::Delegated)
    );

    // A person's session hands on its own origin, whichever it is. Issued
    // directly, as a sign-in would issue them, so no password is hashed here.
    for origin in [SessionOrigin::Password, SessionOrigin::Oidc] {
        let person = state
            .auth
            .issue_session_for_account(account, "Signed in", &[], origin, None, None)
            .await
            .unwrap();
        let credential = credential_of(&state, &person.access_token).await;
        assert_eq!(credential, CredentialKind::Session(origin));
        assert!(credential.is_interactive());
        let paired = pair_a_device(&router, &person.access_token, "Paired by a person").await;
        let paired_access = paired["access_token"].as_str().unwrap();
        assert_eq!(stored_origin(&state, paired_access).await, origin.as_str());
    }
}
