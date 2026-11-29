//! What is checked of the provider's answers (RFC-031 decision 10). Each case
//! is one attempt whose ID token or userinfo answer is wrong in one way; each
//! is refused, and no account comes of it.

use super::*;

/// Runs one attempt whose ID token is `token(claims)` and whose userinfo
/// answers `userinfo`, and returns the refusal.
async fn refused_with(
    harness: &Harness,
    token: impl FnOnce(&Harness, Value) -> String,
    claim_changes: Value,
    userinfo: Value,
) -> (StatusCode, String) {
    let started = start(harness).await;
    let mut claims = claims(harness, &started, "subject-bad", "bad-token");
    merge(&mut claims, &claim_changes);
    let code = format!("code-{}", Uuid::new_v4());
    issue(harness, &started, &code, token(harness, claims), userinfo);
    code_of(complete(harness, &started, &code).await).await
}

/// How a case's ID token is made from its claims.
type Signer = Box<dyn FnOnce(&Harness, Value) -> String>;

fn signed(harness: &Harness, claims: Value) -> String {
    harness.provider.id_token(&claims)
}

#[tokio::test]
async fn every_wrong_id_token_is_refused() {
    let harness = harness(|_| {}).await;
    let now = now_ms() / 1_000;
    let other_issuer = "http://127.0.0.1:1";
    let cases: Vec<(&str, Signer, Value)> = vec![
        (
            "alg none",
            Box::new(|harness, claims| {
                harness
                    .provider
                    .sign(json!({"alg": "none", "typ": "JWT"}), &claims)
            }),
            json!({}),
        ),
        (
            "an HMAC algorithm",
            Box::new(|harness, claims| {
                harness.provider.sign(
                    json!({"alg": "HS256", "typ": "JWT", "kid": provider::KID}),
                    &claims,
                )
            }),
            json!({}),
        ),
        (
            "an unknown kid",
            Box::new(|harness, claims| {
                harness.provider.sign(
                    json!({"alg": "ES256", "typ": "JWT", "kid": "not-a-key"}),
                    &claims,
                )
            }),
            json!({}),
        ),
        (
            "another iss",
            Box::new(signed),
            json!({"iss": other_issuer}),
        ),
        (
            "another aud",
            Box::new(signed),
            json!({"aud": "another-client"}),
        ),
        (
            "an aud naming the client and another, beside an azp naming the client",
            Box::new(signed),
            json!({"aud": [CLIENT_ID, "another-client"], "azp": CLIENT_ID}),
        ),
        (
            "an azp naming another client",
            Box::new(signed),
            json!({"azp": "another-client"}),
        ),
        (
            "an expired exp",
            Box::new(signed),
            json!({"exp": now - 120}),
        ),
        (
            "an iat in the future",
            Box::new(signed),
            json!({"iat": now + 600, "exp": now + 900}),
        ),
        (
            "another nonce",
            Box::new(signed),
            json!({"nonce": "not-the-nonce"}),
        ),
        ("an empty sub", Box::new(signed), json!({"sub": ""})),
    ];
    for (case, token, changes) in cases {
        let (status, code) =
            refused_with(&harness, token, changes, json!({"sub": "subject-bad"})).await;
        assert_eq!(
            (status, code.as_str()),
            (StatusCode::BAD_REQUEST, "oidc_failed"),
            "{case}"
        );
    }
    assert!(account_named(&harness.state, "bad-token").await.is_none());
}

#[tokio::test]
async fn a_minute_of_clock_disagreement_is_tolerated() {
    let harness = harness(|_| {}).await;
    let now = now_ms() / 1_000;
    let response = sign_in(
        &harness,
        "subject-skew",
        "skew",
        json!({"exp": now - 30, "iat": now + 30}),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn userinfo_about_someone_else_is_refused() {
    let harness = harness(|_| {}).await;
    let (status, code) = refused_with(
        &harness,
        signed,
        json!({}),
        json!({"sub": "subject-someone-else"}),
    )
    .await;
    assert_eq!(
        (status, code.as_str()),
        (StatusCode::BAD_REQUEST, "oidc_failed")
    );
    assert!(account_named(&harness.state, "bad-token").await.is_none());
}

#[tokio::test]
async fn an_unknown_kid_fetches_the_keys_again_at_most_once_a_minute() {
    let harness = harness(|_| {}).await;
    let unknown = |harness: &Harness, claims: Value| {
        harness.provider.sign(
            json!({"alg": "ES256", "typ": "JWT", "kid": "rotated-away"}),
            &claims,
        )
    };
    let fetches = |harness: &Harness| harness.provider.knobs.lock().unwrap().keys_fetches;
    refused_with(&harness, unknown, json!({}), json!({"sub": "subject-bad"})).await;
    let after_first = fetches(&harness);
    assert!(after_first >= 1);
    for _ in 0..3 {
        refused_with(&harness, unknown, json!({}), json!({"sub": "subject-bad"})).await;
    }
    assert_eq!(
        fetches(&harness),
        after_first,
        "a stream of unknown kids within a minute fetches nothing more"
    );
}
