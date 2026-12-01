use super::*;

fn lookup<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |name| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    }
}

const BASE: [(&str, &str); 3] = [
    (
        "WAVEFLOW_OIDC_ISSUER",
        "https://idp.example.org/application/o/waveflow/",
    ),
    ("WAVEFLOW_OIDC_CLIENT_ID", "waveflow"),
    ("WAVEFLOW_OIDC_CLIENT_SECRET", "a-secret"),
];

fn with(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    let mut pairs = BASE.to_vec();
    pairs.extend_from_slice(extra);
    pairs
}

#[test]
fn no_issuer_is_no_oidc() {
    assert!(
        settings_from(&lookup(&[]), Some("https://music.example.org"))
            .unwrap()
            .is_none()
    );
}

#[test]
fn the_provider_only_mode_needs_a_provider() {
    let pairs = with(&[("WAVEFLOW_OIDC_ONLY", "true")]);
    let settings = settings_from(&lookup(&pairs), Some("https://music.example.org"))
        .unwrap()
        .unwrap();
    assert!(settings.only);
    // Without an issuer nobody could sign in at all: refused, not ignored.
    assert!(settings_from(
        &lookup(&[("WAVEFLOW_OIDC_ONLY", "true")]),
        Some("https://music.example.org")
    )
    .is_err());
    assert!(settings_from(
        &lookup(&[("WAVEFLOW_OIDC_ONLY", "false")]),
        Some("https://music.example.org")
    )
    .unwrap()
    .is_none());
    let pairs = with(&[("WAVEFLOW_OIDC_ONLY", "maybe")]);
    assert!(settings_from(&lookup(&pairs), Some("https://music.example.org")).is_err());
}

#[test]
fn a_full_set_reads_with_its_defaults() {
    let pairs = with(&[]);
    let settings = settings_from(&lookup(&pairs), Some("https://music.example.org"))
        .unwrap()
        .unwrap();
    // The issuer is kept as typed, trailing slash included: the comparison with
    // `iss` is exact.
    assert_eq!(
        settings.issuer,
        "https://idp.example.org/application/o/waveflow/"
    );
    assert_eq!(settings.scopes, ["openid", "profile"]);
    assert_eq!(settings.username_claim, "preferred_username");
    assert_eq!(settings.groups_claim, "groups");
    assert!(settings.auto_create);
    assert!(!settings.only, "alongside a password unless asked");
    assert!(!settings.autostart, "a button unless asked");
    assert!(
        !settings.end_session,
        "the provider's session is left alone unless asked"
    );
    assert_eq!(
        settings.post_logout_redirect_uri,
        "https://music.example.org/login"
    );
    assert!(settings.allowed_groups.is_empty());
    assert_eq!(settings.admin_group, None);
    assert_eq!(
        settings.token_auth_method,
        TokenAuthMethod::ClientSecretBasic
    );
    assert_eq!(
        settings.redirect_uri,
        "https://music.example.org/login/oidc"
    );
    assert!(
        !format!("{settings:?}").contains("a-secret"),
        "the secret is never printed"
    );
}

#[test]
fn openid_is_always_asked_for() {
    let pairs = with(&[("WAVEFLOW_OIDC_SCOPES", "profile, groups email")]);
    let settings = settings_from(&lookup(&pairs), Some("https://music.example.org"))
        .unwrap()
        .unwrap();
    assert_eq!(settings.scopes, ["openid", "profile", "groups", "email"]);
}

#[test]
fn a_half_configured_provider_refuses_to_boot() {
    for pairs in [
        vec![("WAVEFLOW_OIDC_ISSUER", "https://idp.example.org")],
        vec![
            ("WAVEFLOW_OIDC_ISSUER", "https://idp.example.org"),
            ("WAVEFLOW_OIDC_CLIENT_ID", "waveflow"),
        ],
        vec![("WAVEFLOW_OIDC_CLIENT_ID", "waveflow")],
        vec![("WAVEFLOW_OIDC_CLIENT_SECRET", "a-secret")],
    ] {
        assert!(
            settings_from(&lookup(&pairs), Some("https://music.example.org")).is_err(),
            "{pairs:?}"
        );
    }
}

#[test]
fn the_public_url_is_required_and_must_be_https_outside_loopback() {
    let pairs = with(&[]);
    assert!(settings_from(&lookup(&pairs), None).is_err());
    assert!(settings_from(&lookup(&pairs), Some("http://music.example.org")).is_err());
    assert!(settings_from(&lookup(&pairs), Some("http://192.168.1.10:4533")).is_err());
    for loopback in [
        "http://localhost:4533",
        "http://127.0.0.1:4533",
        "http://[::1]:4533",
    ] {
        let mut pairs = pairs.clone();
        pairs[0] = ("WAVEFLOW_OIDC_ISSUER", "http://localhost:9000/");
        assert!(
            settings_from(&lookup(&pairs), Some(loopback))
                .unwrap()
                .is_some(),
            "{loopback}"
        );
    }
}

#[test]
fn the_issuer_must_be_https_outside_loopback() {
    for issuer in [
        "http://idp.example.org",
        "http://192.168.1.2:9000",
        "not a url",
    ] {
        let mut pairs = with(&[]);
        pairs[0] = ("WAVEFLOW_OIDC_ISSUER", issuer);
        assert!(
            settings_from(&lookup(&pairs), Some("https://music.example.org")).is_err(),
            "{issuer}"
        );
    }
    // A name that resolves to a loopback address is not a loopback host.
    let mut pairs = with(&[]);
    pairs[0] = ("WAVEFLOW_OIDC_ISSUER", "http://localhost.example.org");
    assert!(settings_from(&lookup(&pairs), Some("https://music.example.org")).is_err());
}

#[test]
fn an_issuer_has_no_query_and_no_fragment() {
    for issuer in [
        "https://idp.example.org/tenant?region=eu",
        "https://idp.example.org/tenant?",
        "https://idp.example.org/tenant#eu",
    ] {
        let mut pairs = with(&[]);
        pairs[0] = ("WAVEFLOW_OIDC_ISSUER", issuer);
        assert!(
            settings_from(&lookup(&pairs), Some("https://music.example.org")).is_err(),
            "{issuer}"
        );
    }
    // A path ending in `/` is kept exactly as typed.
    let mut pairs = with(&[]);
    pairs[0] = ("WAVEFLOW_OIDC_ISSUER", "https://idp.example.org/tenant/");
    let settings = settings_from(&lookup(&pairs), Some("https://music.example.org"))
        .unwrap()
        .unwrap();
    assert_eq!(settings.issuer, "https://idp.example.org/tenant/");
}

#[test]
fn groups_and_methods_are_checked() {
    let pairs = with(&[("WAVEFLOW_OIDC_ALLOWED_GROUPS", "music, ,family")]);
    assert!(settings_from(&lookup(&pairs), Some("https://music.example.org")).is_err());
    let pairs = with(&[("WAVEFLOW_OIDC_TOKEN_AUTH_METHOD", "private_key_jwt")]);
    assert!(settings_from(&lookup(&pairs), Some("https://music.example.org")).is_err());
    let pairs = with(&[
        ("WAVEFLOW_OIDC_ALLOWED_GROUPS", "music, family"),
        ("WAVEFLOW_OIDC_ADMIN_GROUP", "admins"),
        ("WAVEFLOW_OIDC_AUTO_CREATE", "false"),
        ("WAVEFLOW_OIDC_TOKEN_AUTH_METHOD", "client_secret_post"),
    ]);
    let settings = settings_from(&lookup(&pairs), Some("https://music.example.org"))
        .unwrap()
        .unwrap();
    assert_eq!(settings.allowed_groups, ["music", "family"]);
    assert_eq!(settings.admin_group.as_deref(), Some("admins"));
    assert!(!settings.auto_create);
    assert_eq!(
        settings.token_auth_method,
        TokenAuthMethod::ClientSecretPost
    );
}

#[test]
fn autostart_is_opt_in() {
    let pairs = with(&[("WAVEFLOW_OIDC_AUTOSTART", "true")]);
    let settings = settings_from(&lookup(&pairs), Some("https://music.example.org"))
        .unwrap()
        .unwrap();
    assert!(settings.autostart);

    let pairs = with(&[("WAVEFLOW_OIDC_AUTOSTART", "false")]);
    let settings = settings_from(&lookup(&pairs), Some("https://music.example.org"))
        .unwrap()
        .unwrap();
    assert!(!settings.autostart);

    let pairs = with(&[("WAVEFLOW_OIDC_AUTOSTART", "maybe")]);
    assert!(settings_from(&lookup(&pairs), Some("https://music.example.org")).is_err());
}

#[test]
fn signing_out_of_the_provider_is_opt_in() {
    let pairs = with(&[("WAVEFLOW_OIDC_END_SESSION", "true")]);
    let settings = settings_from(&lookup(&pairs), Some("https://music.example.org/"))
        .unwrap()
        .unwrap();
    assert!(settings.end_session);
    // One trailing slash of the public address comes off, as for the
    // redirect address.
    assert_eq!(
        settings.post_logout_redirect_uri,
        "https://music.example.org/login"
    );

    let pairs = with(&[("WAVEFLOW_OIDC_END_SESSION", "sometimes")]);
    assert!(settings_from(&lookup(&pairs), Some("https://music.example.org")).is_err());
}
