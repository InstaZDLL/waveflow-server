//! The issuer an authorization response names (RFC 9207): the origin the
//! browser is on, and nothing the server did not check.

use super::*;
use axum::http::HeaderValue;

const REDIRECT: &str = "http://127.0.0.1:49152/wf/callback";
const PREFIX: &str = "/api/hassio_ingress/tok_42";

struct Server {
    _temp: tempfile::TempDir,
    main: axum::Router,
    ingress: axum::Router,
    token: String,
}

/// A server with the public URL and the `WAVEFLOW_ALLOWED_ORIGINS` given, and
/// a credential that may consent.
async fn server(public_url: Option<&str>, allowed_origins: &[&'static str]) -> Server {
    let (temp, mut config, mut state) = test_app().await;
    config.public_url = public_url.map(str::to_owned);
    config.allowed_origins = allowed_origins
        .iter()
        .map(|origin| HeaderValue::from_static(origin))
        .collect();
    state.public_url = config.public_url.clone();
    let user = state
        .db
        .create_account("issuer-user", "unused", AccountRole::User, now_ms())
        .await
        .unwrap();
    let token = security::generate_token("wfapi_");
    state
        .db
        .create_api_token(
            waveflow_server::storage::database::NewApiToken {
                actor_id: user,
                user_id: user,
                name: "Consent",
                token_hash: &security::token_hash(&token),
                scopes: &[],
                expires_at: None,
                authorizing_token_id: None,
            },
            now_ms(),
        )
        .await
        .unwrap();
    let main = waveflow_server::app(&config, state);
    Server {
        _temp: temp,
        ingress: waveflow_server::ingress_app(main.clone()),
        main,
        token,
    }
}

impl Server {
    async fn consent(
        &self,
        router: &axum::Router,
        redirect_uri: &str,
        headers: &[(&'static str, &str)],
    ) -> axum::response::Response {
        let mut request = json_request(
            "/api/v2/oauth/authorize",
            serde_json::json!({
                "client_id": "com.waveflow.desktop",
                "redirect_uri": redirect_uri,
                "code_challenge": waveflow_server::auth::oauth::challenge_for(&"v".repeat(43)),
                "code_challenge_method": "S256",
                "state": "opaque-state",
                "device_name": "WaveFlow Desktop"
            }),
        );
        let sent = request.headers_mut();
        sent.insert(
            "authorization",
            format!("Bearer {}", self.token).parse().unwrap(),
        );
        for (name, value) in headers {
            sent.insert(*name, value.parse().unwrap());
        }
        router.clone().oneshot(request).await.unwrap()
    }

    /// Every `iss` of the response to a consent given with these headers.
    async fn issuers(
        &self,
        router: &axum::Router,
        headers: &[(&'static str, &str)],
    ) -> Vec<String> {
        let response = self.consent(router, REDIRECT, headers).await;
        assert_eq!(response.status(), StatusCode::OK, "{headers:?}");
        let body = json_body(response).await;
        let redirect = url::Url::parse(body["redirect_to"].as_str().unwrap()).unwrap();
        // Whatever the issuer, the response is otherwise what it was.
        let named = |wanted: &str| -> Vec<String> {
            redirect
                .query_pairs()
                .filter(|(name, _)| name == wanted)
                .map(|(_, value)| value.into_owned())
                .collect()
        };
        assert_eq!(named("code").len(), 1, "{redirect}");
        assert_eq!(named("state"), ["opaque-state"], "{redirect}");
        named("iss")
    }
}

#[tokio::test]
async fn without_a_public_url_the_issuer_is_the_origin_that_matches_the_host() {
    let server = server(None, &["https://player.example.com"]).await;
    for (origin, host, expected) in [
        // A server on the local network, over plain http.
        (
            "http://192.168.1.10:4533",
            "192.168.1.10:4533",
            "http://192.168.1.10:4533",
        ),
        ("http://nas.local", "nas.local", "http://nas.local"),
        (
            "http://[fd00::10]:4533",
            "[fd00::10]:4533",
            "http://[fd00::10]:4533",
        ),
        // Behind a proxy that ends TLS and keeps `Host`: the scheme is the
        // browser's, not the one the server is reached with.
        (
            "https://music.example.com",
            "music.example.com",
            "https://music.example.com",
        ),
        // A default port is left out, a custom one is kept.
        (
            "https://music.example.com:443",
            "music.example.com",
            "https://music.example.com",
        ),
        (
            "https://music.example.com:8443",
            "music.example.com:8443",
            "https://music.example.com:8443",
        ),
    ] {
        assert_eq!(
            server
                .issuers(&server.main, &[("origin", origin), ("host", host)])
                .await,
            [expected],
            "{origin} on {host}"
        );
    }
}

/// A caller that is not the server's own page is still answered, and the
/// response names no issuer rather than one the server did not verify.
#[tokio::test]
async fn an_unverified_origin_is_never_named() {
    let server = server(None, &["https://player.example.com"]).await;
    let none: [String; 0] = [];
    let host = ("host", "192.168.1.10:4533");
    for headers in [
        vec![host],
        vec![host, ("origin", "null")],
        vec![host, ("origin", "http://192.168.1.11:4533")],
        vec![host, ("origin", "http://192.168.1.10")],
        vec![host, ("origin", "http://192.168.1.10:4533/path")],
        // Allowed to call the API from its own pages, which does not make it
        // the server's address.
        vec![host, ("origin", "https://player.example.com")],
        // Anyone may send these on the main listener.
        vec![
            host,
            ("origin", "https://ha.example.org"),
            ("x-forwarded-host", "ha.example.org"),
            ("x-ingress-path", PREFIX),
        ],
    ] {
        assert_eq!(server.issuers(&server.main, &headers).await, none);
    }
}

#[tokio::test]
async fn a_public_url_is_the_issuer_whatever_the_request_says() {
    let server = server(Some("https://music.example.com"), &[]).await;
    let host = ("host", "waveflow:4533");
    for headers in [
        vec![host],
        vec![host, ("origin", "https://music.example.com")],
        vec![
            ("host", "192.168.1.10:4533"),
            ("origin", "http://192.168.1.10:4533"),
        ],
        vec![host, ("origin", "https://player.example.com")],
    ] {
        assert_eq!(
            server.issuers(&server.main, &headers).await,
            ["https://music.example.com"],
            "{headers:?}"
        );
    }
}

/// Under ingress the browser is on Home Assistant's address, public URL or
/// not, and the prefix is no part of an origin.
#[tokio::test]
async fn under_ingress_the_issuer_is_home_assistants_origin() {
    for public_url in [None, Some("https://music.example.com")] {
        let server = server(public_url, &[]).await;
        let prefix = ("x-ingress-path", PREFIX);
        assert_eq!(
            server
                .issuers(
                    &server.ingress,
                    &[
                        prefix,
                        ("host", "homeassistant.local:8123"),
                        ("origin", "http://homeassistant.local:8123"),
                    ],
                )
                .await,
            ["http://homeassistant.local:8123"],
            "{public_url:?}"
        );
        // A proxy ahead of Home Assistant that rewrites `Host`.
        let rewritten = [
            prefix,
            ("host", "homeassistant:8123"),
            ("x-forwarded-host", "ha.example.org"),
        ];
        let mut own_page = rewritten.to_vec();
        own_page.push(("origin", "https://ha.example.org"));
        assert_eq!(
            server.issuers(&server.ingress, &own_page).await,
            ["https://ha.example.org"],
            "{public_url:?}"
        );
        let mut elsewhere = rewritten.to_vec();
        elsewhere.push(("origin", "https://other.example.org"));
        assert!(server.issuers(&server.ingress, &elsewhere).await.is_empty());
    }
}

#[tokio::test]
async fn a_redirect_that_already_names_a_response_parameter_is_refused() {
    let server = server(Some("https://music.example.com"), &[]).await;
    for (query, expected) in [
        ("?flow=desktop", StatusCode::OK),
        (
            "?iss=https://other.example.com",
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        ("?flow=desktop&state=x", StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        let response = server
            .consent(&server.main, &format!("{REDIRECT}{query}"), &[])
            .await;
        assert_eq!(response.status(), expected, "{query}");
    }
}

/// A native client reads, before it opens the browser, the one address the
/// sign-in page works at: the public URL's origin when one is set, and
/// nothing where the page works at whatever address reaches it.
#[tokio::test]
async fn the_sign_in_methods_name_the_address_the_browser_must_be_on() {
    async fn methods(router: &axum::Router, headers: &[(&str, &str)]) -> serde_json::Value {
        let mut request = Request::get("/api/v2/web/auth/methods");
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        json_body(
            router
                .clone()
                .oneshot(request.body(Body::empty()).unwrap())
                .await
                .unwrap(),
        )
        .await
    }

    // Asked through another address than the public one, which is the case
    // the field is for: a path and a trailing slash are no part of an origin.
    let set = server(Some("https://music.example.com/"), &[]).await;
    let answer = methods(&set.main, &[("host", "192.168.1.10:4533")]).await;
    assert_eq!(answer["public_url"], "https://music.example.com");

    // Without one the answer is what it was: the key is not there at all.
    let unset = server(None, &[]).await;
    let answer = methods(&unset.main, &[("host", "192.168.1.10:4533")]).await;
    assert!(omits(&answer, "public_url"), "{answer}");

    // Under ingress the check reads Home Assistant's address, not this one.
    let answer = methods(
        &set.ingress,
        &[
            ("x-ingress-path", PREFIX),
            ("host", "homeassistant.local:8123"),
        ],
    )
    .await;
    assert!(omits(&answer, "public_url"), "{answer}");
}
