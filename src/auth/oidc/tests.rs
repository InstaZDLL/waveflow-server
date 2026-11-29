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
