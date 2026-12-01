use super::*;

fn secret_box() -> SecretBox {
    SecretBox::from_key_bytes(&[7u8; 32]).unwrap()
}

fn attempt(expires_at: i64) -> Attempt {
    Attempt {
        purpose: Purpose::SignIn,
        state: "the-state".into(),
        nonce: "the-nonce".into(),
        verifier: "the-verifier".into(),
        binding_hash: attempt::binding_hash("the-binding"),
        device_name: "Firefox".into(),
        return_to: "https://music.example.org/".into(),
        expires_at,
    }
}

#[test]
fn an_attempt_opens_only_as_sealed_and_only_in_time() {
    let secret_box = secret_box();
    let sealed = attempt(2_000).seal(&secret_box).unwrap();
    assert_eq!(
        Attempt::open(&sealed, &secret_box, 1_000),
        Some(attempt(2_000))
    );
    // Expired.
    assert_eq!(Attempt::open(&sealed, &secret_box, 2_000), None);
    // Under another key.
    let other = SecretBox::from_key_bytes(&[8u8; 32]).unwrap();
    assert_eq!(Attempt::open(&sealed, &other, 1_000), None);
    // Tampered with: one character changed anywhere fails the tag.
    let mut tampered = sealed.clone().into_bytes();
    let middle = tampered.len() / 2;
    tampered[middle] = if tampered[middle] == b'A' { b'B' } else { b'A' };
    assert_eq!(
        Attempt::open(&String::from_utf8(tampered).unwrap(), &secret_box, 1_000),
        None
    );
    // Garbage, and a giant.
    assert_eq!(
        Attempt::open("not base64 at all!", &secret_box, 1_000),
        None
    );
    assert_eq!(Attempt::open(&"A".repeat(20_000), &secret_box, 1_000), None);
}

#[test]
fn a_value_sealed_for_something_else_is_not_an_attempt() {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let secret_box = secret_box();
    // Valid JSON for an attempt, sealed under the same key without the kind:
    // what a stream ticket or a Subsonic password would look like.
    let json = serde_json::to_vec(&attempt(2_000)).unwrap();
    let sealed = secret_box.encrypt(&json).unwrap();
    let mut bytes = sealed.nonce.to_vec();
    bytes.extend(sealed.ciphertext);
    assert_eq!(
        Attempt::open(&URL_SAFE_NO_PAD.encode(bytes), &secret_box, 1_000),
        None
    );
}

#[test]
fn state_and_binding_must_both_match() {
    let attempt = attempt(2_000);
    assert!(attempt.has_state("the-state"));
    assert!(!attempt.has_state("another-state"));
    assert!(attempt.binds("the-binding"));
    assert!(!attempt.binds("another-binding"));
    assert!(!attempt.binds(""));
}

#[test]
fn a_return_address_stays_on_the_public_origin() {
    let public = "https://music.example.org";
    let root = "https://music.example.org/";
    assert_eq!(resolve_return_to(public, None), root);
    assert_eq!(resolve_return_to(public, Some("")), root);
    assert_eq!(
        resolve_return_to(public, Some("/authorize?client_id=x&state=y")),
        "https://music.example.org/authorize?client_id=x&state=y"
    );
    for hostile in [
        "//evil.example",
        "/\\evil.example",
        "/\t/evil.example",
        "/\n/evil.example",
        "https://evil.example/",
        "evil.example",
        "javascript:alert(1)",
    ] {
        assert_eq!(
            resolve_return_to(public, Some(hostile)),
            root,
            "{hostile:?}"
        );
    }
    // A control character is refused outright, even where the rest would stay
    // on the public origin: a browser drops a tab, a parser escapes a bell,
    // and neither should decide where a sign-in lands.
    for held in ["/albums	/x", "/albums/x", "/albums"] {
        assert_eq!(resolve_return_to(public, Some(held)), root, "{held:?}");
    }
    // Resolved on the public origin to the path `//evil.example`: what is
    // returned is the absolute URL, which a browser cannot read as another
    // host, never that path alone.
    let dotted = resolve_return_to(public, Some("/a/..//evil.example"));
    assert!(dotted.starts_with("https://music.example.org/"), "{dotted}");
    assert_eq!(
        url::Url::parse(&dotted).unwrap().host_str(),
        Some("music.example.org")
    );
}

/// What `start` seals, `complete` must open: a return address long enough to
/// push the attempt past [`attempt::MAX_FLOW_BYTES`] is not carried.
#[test]
fn every_attempt_start_seals_is_one_complete_opens() {
    let public = "https://music.example.org";
    let long = format!("/authorize?{}", "a".repeat(10 * 1024));
    assert_eq!(
        resolve_return_to(public, Some(&long)),
        "https://music.example.org/"
    );
    let longest = format!(
        "/authorize?{}",
        "a".repeat(attempt::MAX_RETURN_TO_BYTES - public.len() - "/authorize?".len())
    );
    let kept = resolve_return_to(public, Some(&longest));
    assert_eq!(kept.len(), attempt::MAX_RETURN_TO_BYTES);
    // Every other field at its largest: a device name of 120 control
    // characters, each six bytes once escaped into JSON.
    let secret_box = secret_box();
    let worst = Attempt {
        device_name: "\u{1}".repeat(120),
        return_to: kept.clone(),
        ..attempt(2_000)
    };
    let sealed = worst.seal(&secret_box).unwrap();
    assert!(sealed.len() <= attempt::MAX_FLOW_BYTES, "{}", sealed.len());
    assert_eq!(Attempt::open(&sealed, &secret_box, 1_000), Some(worst));
}

#[test]
fn a_state_is_spent_once_and_the_set_fails_closed() {
    let spent = spent::SpentStates::default();
    assert_eq!(spent.reserve_within("one", 2_000, 1_000, 2), Ok(()));
    assert_eq!(
        spent.reserve_within("one", 2_000, 1_000, 2),
        Err(Unreserved::AlreadySpent)
    );
    assert_eq!(spent.reserve_within("two", 3_000, 1_000, 2), Ok(()));
    // Full of live entries: refused, and nothing is evicted.
    assert_eq!(
        spent.reserve_within("three", 3_000, 1_000, 2),
        Err(Unreserved::Full)
    );
    assert_eq!(
        spent.reserve_within("one", 2_000, 1_000, 2),
        Err(Unreserved::AlreadySpent)
    );
    // Once `one` has expired it is pruned, and only then is there room.
    assert_eq!(spent.reserve_within("three", 3_000, 2_500, 2), Ok(()));
}

#[test]
fn groups_are_an_array_or_one_string() {
    assert_eq!(
        groups_of(Some(&serde_json::json!(["music", "Admins", 7]))),
        ["music", "Admins"]
    );
    assert_eq!(groups_of(Some(&serde_json::json!("music"))), ["music"]);
    assert!(groups_of(Some(&serde_json::json!({"music": true}))).is_empty());
    assert!(groups_of(None).is_empty());
}

#[test]
fn only_asymmetric_algorithms_are_ever_allowed() {
    use openidconnect::core::CoreJwsSigningAlgorithm as Alg;
    let listed = |names: &[&str]| {
        names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        provider::allowed_algorithms(&listed(&["HS256", "RS256", "none"])),
        [Alg::RsaSsaPkcs1V15Sha256]
    );
    assert!(provider::allowed_algorithms(&listed(&["HS256", "HS512"])).is_empty());
    assert_eq!(provider::allowed_algorithms(&[]).len(), 4);
}

/// An encrypted ID token — a JWE, as Authentik sends one once an encryption
/// key is set on the provider — is named as such in the log, so the operator
/// looks at the provider's settings rather than at this server. Five segments
/// whose header names no `enc` are not called encrypted.
#[test]
fn an_encrypted_id_token_is_named_in_the_log() {
    // {"alg":"RSA-OAEP-256","enc":"A256CBC-HS512"}
    let encrypted =
        "eyJhbGciOiJSU0EtT0FFUC0yNTYiLCJlbmMiOiJBMjU2Q0JDLUhTNTEyIn0.key.iv.ciphertext.tag";
    assert!(provider::unreadable_id_token(encrypted).contains("encrypted"));
    assert!(provider::unreadable_id_token(encrypted).contains("encryption of ID tokens"));
    // {"alg":"RS256"}, in five segments: not a JWE.
    assert_eq!(
        provider::unreadable_id_token("eyJhbGciOiJSUzI1NiJ9.a.b.c.d"),
        "the ID token cannot be read"
    );
    assert_eq!(
        provider::unreadable_id_token("not-a-token"),
        "the ID token cannot be read"
    );
    assert_eq!(
        provider::unreadable_id_token("a.b.c"),
        "the ID token cannot be read"
    );
}

#[test]
fn an_endpoint_is_https_unless_issuer_and_endpoint_are_both_on_loopback() {
    let url = |value: &str| url::Url::parse(value).unwrap();
    let https_issuer = url("https://idp.example.org/");
    let loopback_issuer = url("http://127.0.0.1:9000/");
    assert!(provider::endpoint_allowed(
        &https_issuer,
        &url("https://idp.example.org/token")
    ));
    // An https issuer whose document names http, even on loopback.
    assert!(!provider::endpoint_allowed(
        &https_issuer,
        &url("http://idp.example.org/token")
    ));
    assert!(!provider::endpoint_allowed(
        &https_issuer,
        &url("http://127.0.0.1/token")
    ));
    // A trial on the same machine.
    assert!(provider::endpoint_allowed(
        &loopback_issuer,
        &url("http://127.0.0.1:9000/token")
    ));
    assert!(provider::endpoint_allowed(
        &loopback_issuer,
        &url("http://localhost:9000/keys")
    ));
    // …but not an http endpoint elsewhere, nor another scheme.
    assert!(!provider::endpoint_allowed(
        &loopback_issuer,
        &url("http://192.168.1.2:9000/token")
    ));
    assert!(!provider::endpoint_allowed(
        &loopback_issuer,
        &url("ftp://127.0.0.1/keys")
    ));
    // An http issuer that is not on loopback cannot have been configured, and
    // its endpoints would not pass either.
    assert!(!provider::endpoint_allowed(
        &url("http://idp.lan/"),
        &url("http://idp.lan/token")
    ));
}

/// A keys endpoint at `/a/keys` and `/b/keys` that counts its requests and
/// answers 500 while `failing` is set.
async fn keys_server() -> (
    String,
    std::sync::Arc<std::sync::Mutex<(usize, usize)>>,
    std::sync::Arc<std::sync::atomic::AtomicBool>,
) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    let counts = Arc::new(Mutex::new((0usize, 0usize)));
    let failing = Arc::new(AtomicBool::new(false));
    let answer = |failing: &AtomicBool| {
        if failing.load(Ordering::SeqCst) {
            axum::http::StatusCode::INTERNAL_SERVER_ERROR.into_response()
        } else {
            axum::Json(serde_json::json!({ "keys": [] })).into_response()
        }
    };
    use axum::response::IntoResponse;
    let router = axum::Router::new()
        .route(
            "/a/keys",
            axum::routing::get({
                let (counts, failing) = (Arc::clone(&counts), Arc::clone(&failing));
                move || async move {
                    counts.lock().unwrap().0 += 1;
                    answer(&failing)
                }
            }),
        )
        .route(
            "/b/keys",
            axum::routing::get({
                let (counts, failing) = (Arc::clone(&counts), Arc::clone(&failing));
                move || async move {
                    counts.lock().unwrap().1 += 1;
                    answer(&failing)
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    (address, counts, failing)
}

fn discovery_with_keys_at(jwks_uri: &str) -> Discovery {
    let url = |value: &str| url::Url::parse(value).unwrap();
    Discovery {
        authorization_endpoint: url("http://127.0.0.1/authorize"),
        token_endpoint: url("http://127.0.0.1/token"),
        userinfo_endpoint: None,
        jwks_uri: url(jwks_uri),
        algorithms: provider::allowed_algorithms(&[]),
        end_session_endpoint: None,
    }
}

fn provider_at(address: &str) -> provider::Provider {
    let settings = OidcSettings {
        issuer: address.to_owned(),
        client_id: "client".into(),
        client_secret: "secret".into(),
        scopes: vec!["openid".into()],
        name: "IdP".into(),
        username_claim: "preferred_username".into(),
        groups_claim: "groups".into(),
        allowed_groups: Vec::new(),
        admin_group: None,
        auto_create: false,
        token_auth_method: crate::config::TokenAuthMethod::ClientSecretBasic,
        only: false,
        autostart: false,
        end_session: false,
        post_logout_redirect_uri: "http://localhost:4533/login".into(),
        redirect_uri: "http://localhost:4533/login/oidc".into(),
    };
    provider::Provider::new(settings, Duration::from_secs(5)).unwrap()
}

#[tokio::test]
async fn keys_that_could_not_be_fetched_are_not_asked_for_again_within_the_minute() {
    use std::sync::atomic::Ordering;
    let (address, counts, failing) = keys_server().await;
    let provider = provider_at(&address);
    let a = discovery_with_keys_at(&format!("{address}/a/keys"));
    let b = discovery_with_keys_at(&format!("{address}/b/keys"));
    failing.store(true, Ordering::SeqCst);
    assert!(provider.keys(&a, false).await.is_err());
    assert_eq!(*counts.lock().unwrap(), (1, 0));
    // Nothing held for this address, and tried a moment ago: unavailable,
    // without another request, however many sign-ins ask.
    for refetch in [false, true, false] {
        assert!(provider.keys(&a, refetch).await.is_err());
    }
    assert_eq!(*counts.lock().unwrap(), (1, 0));
    // A minute after the failed attempt, it is asked again.
    failing.store(false, Ordering::SeqCst);
    provider.age_keys_attempt(Duration::from_secs(61)).await;
    provider.keys(&a, false).await.unwrap();
    assert_eq!(*counts.lock().unwrap(), (2, 0));
    // Another address is another endpoint: the minute of the first does not
    // hold it back.
    provider.keys(&b, false).await.unwrap();
    assert_eq!(*counts.lock().unwrap(), (2, 1));
}

#[tokio::test]
async fn keys_are_held_per_address_and_a_failed_fetch_waits_like_a_good_one() {
    use std::sync::atomic::Ordering;
    let (address, counts, failing) = keys_server().await;
    let provider = provider_at(&address);
    let a = discovery_with_keys_at(&format!("{address}/a/keys"));
    let b = discovery_with_keys_at(&format!("{address}/b/keys"));

    provider.keys(&a, false).await.unwrap();
    assert_eq!(*counts.lock().unwrap(), (1, 0));
    // The document now names another address: the set from the first is no
    // cache for it, whatever the minute says.
    provider.keys(&b, false).await.unwrap();
    assert_eq!(*counts.lock().unwrap(), (1, 1));
    // Same address, within the minute: held.
    provider.keys(&b, true).await.unwrap();
    assert_eq!(*counts.lock().unwrap(), (1, 1));

    // A minute later the endpoint fails: one request, and the set is kept.
    provider.age_keys_attempt(Duration::from_secs(61)).await;
    failing.store(true, Ordering::SeqCst);
    assert!(provider.keys(&b, true).await.is_err());
    assert_eq!(*counts.lock().unwrap(), (1, 2));
    // The failed attempt starts the minute too: nothing more is asked.
    for _ in 0..3 {
        provider.keys(&b, true).await.unwrap();
    }
    assert_eq!(*counts.lock().unwrap(), (1, 2));
}
