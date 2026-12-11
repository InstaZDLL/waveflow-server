//! Signing out of the provider too (RFC-031 decision 13): the ID token kept,
//! sealed, beside a web session the provider opened, and the web sign-out that
//! answers the provider's sign-out address with it.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;

use super::*;

const CSRF: &str = "test-csrf";

/// The refresh token a response sets as its cookie.
fn refresh_of(response: &axum::response::Response) -> String {
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .map(|value| value.to_str().unwrap())
        .find_map(|cookie| cookie.strip_prefix("waveflow-refresh="))
        .and_then(|rest| rest.split(';').next())
        .unwrap()
        .to_owned()
}

/// The web sign-out, as the page sends it with `refresh`.
async fn sign_out(harness: &Harness, refresh: &str) -> axum::response::Response {
    harness
        .router
        .clone()
        .oneshot(
            Request::post("/api/v2/web/auth/logout")
                .header("origin", PUBLIC)
                .header(
                    "cookie",
                    format!("waveflow-refresh={refresh}; waveflow-csrf={CSRF}"),
                )
                .header("x-waveflow-csrf", CSRF)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
}

/// A provider that publishes a sign-out address.
fn with_end_session(harness: &Harness) {
    harness.provider.knobs.lock().unwrap().discovery.insert(
        "end_session_endpoint".into(),
        json!(format!("{}/end-session", harness.provider.issuer)),
    );
}

async fn kept(harness: &Harness) -> i64 {
    harness.state.db.session_id_token_count().await.unwrap()
}

/// The claims of an ID token, unverified: the test only reads what it holds.
fn claims_of(id_token: &str) -> Value {
    let payload = id_token.split('.').nth(1).unwrap();
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).unwrap()).unwrap()
}

#[tokio::test]
async fn a_provider_session_signs_out_of_the_provider_with_its_id_token() {
    let harness = harness(|settings| settings.end_session = true).await;
    with_end_session(&harness);
    let response = sign_in(&harness, "subject-ada", "ada", json!({})).await;
    assert_eq!(response.status(), StatusCode::OK);
    let refresh = refresh_of(&response);
    assert_eq!(
        kept(&harness).await,
        1,
        "the ID token is kept beside the session"
    );

    // Sealed, not stored as it came.
    let stored: Vec<u8> = sqlx::query_scalar("SELECT ciphertext FROM session_id_token")
        .fetch_one(harness.state.db.pool())
        .await
        .unwrap();
    assert!(!String::from_utf8_lossy(&stored).contains("eyJ"));

    let signed_out = sign_out(&harness, &refresh).await;
    assert_eq!(signed_out.status(), StatusCode::OK);
    let expired = signed_out
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter(|value| value.to_str().unwrap().contains("Max-Age=0"))
        .count();
    assert_eq!(expired, 2, "the cookies end as for any sign-out");
    let body = json_body(signed_out).await;
    let address = url::Url::parse(body["end_session_url"].as_str().unwrap()).unwrap();
    assert_eq!(
        address.as_str().split('?').next().unwrap(),
        format!("{}/end-session", harness.provider.issuer)
    );
    let query: std::collections::HashMap<_, _> = address.query_pairs().into_owned().collect();
    assert_eq!(query["client_id"], CLIENT_ID);
    assert_eq!(query["post_logout_redirect_uri"], format!("{PUBLIC}/login"));
    let hint = claims_of(&query["id_token_hint"]);
    assert_eq!(hint["sub"], "subject-ada");
    assert_eq!(hint["iss"], harness.provider.issuer);

    // Handed over once: the session is over and its token gone.
    assert_eq!(kept(&harness).await, 0);
    let again = sign_out(&harness, &refresh).await;
    assert_eq!(again.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn nothing_is_kept_or_answered_while_the_setting_is_off() {
    let harness = harness(|_| {}).await;
    with_end_session(&harness);
    let response = sign_in(&harness, "subject-bob", "bob", json!({})).await;
    let refresh = refresh_of(&response);
    assert_eq!(kept(&harness).await, 0);
    assert_eq!(
        sign_out(&harness, &refresh).await.status(),
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn a_provider_without_a_sign_out_address_signs_out_here_only() {
    let harness = harness(|settings| settings.end_session = true).await;
    let response = sign_in(&harness, "subject-cyril", "cyril", json!({})).await;
    assert_eq!(response.status(), StatusCode::OK);
    let refresh = refresh_of(&response);
    assert_eq!(kept(&harness).await, 1);
    assert_eq!(
        sign_out(&harness, &refresh).await.status(),
        StatusCode::NO_CONTENT
    );
    assert_eq!(kept(&harness).await, 0, "the token goes with its session");
}

#[tokio::test]
async fn a_password_session_is_never_sent_to_the_provider() {
    let harness = harness(|settings| settings.end_session = true).await;
    with_end_session(&harness);
    let user = plain_account(&harness.state, "dora").await;
    let tokens = harness
        .state
        .auth
        .issue_session_for_account(
            user,
            "Test browser",
            &[],
            SessionOrigin::Password,
            None,
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        sign_out(&harness, &tokens.refresh_token).await.status(),
        StatusCode::NO_CONTENT
    );
}

#[tokio::test]
async fn every_other_end_of_a_session_deletes_its_token() {
    let harness = harness(|settings| settings.end_session = true).await;
    for (subject, username) in [("subject-eve", "eve"), ("subject-fay", "fay")] {
        let response = sign_in(&harness, subject, username, json!({})).await;
        assert_eq!(response.status(), StatusCode::OK);
    }
    assert_eq!(kept(&harness).await, 2);

    // Revoked by any path, an administrator's included: the trigger.
    sqlx::query(
        "UPDATE session SET revoked_at = 1 WHERE user_id = \
         (SELECT id FROM account WHERE username = 'eve')",
    )
    .execute(harness.state.db.pool())
    .await
    .unwrap();
    assert_eq!(kept(&harness).await, 1);

    // Expired without a sign-out: the boot's sweep.
    let far = now_ms() + 400 * 24 * 60 * 60 * 1_000;
    assert_eq!(
        harness.state.db.sweep_session_id_tokens(far).await.unwrap(),
        1
    );
    assert_eq!(kept(&harness).await, 0);
}
