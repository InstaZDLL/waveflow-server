//! An OpenID Connect provider run in-process, on a loopback port.
//!
//! It serves discovery, keys, a token endpoint and userinfo, as the four
//! providers RFC-031 names do, and signs ID tokens with an ES256 key it holds.
//! What the browser does at the provider — signing in, being sent back with a
//! code — the tests do by hand: they read the `state`, `nonce` and challenge
//! from the address `start` answered, and register a code with [`issue`].

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Form, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::{json, Map, Value};

pub const CLIENT_ID: &str = "waveflow-test";
pub const CLIENT_SECRET: &str = "a client secret only this test knows";
pub const KID: &str = "test-key-1";

/// What one code redeems for.
#[derive(Clone)]
pub struct Grant {
    pub challenge: String,
    pub id_token: String,
    pub access_token: String,
    /// What userinfo answers for `access_token`.
    pub userinfo: Value,
}

#[derive(Default)]
pub struct Knobs {
    pub codes: HashMap<String, Grant>,
    /// Requests that reached the token endpoint, whatever their outcome.
    pub token_requests: usize,
    /// How each token request authenticated: `basic` or `post`.
    pub client_auth: Vec<&'static str>,
    pub keys_fetches: usize,
    /// Merged over the discovery document.
    pub discovery: Map<String, Value>,
    /// When set, the token endpoint sends its headers and then never its
    /// body.
    pub stall_token_body: bool,
}

pub struct MockProvider {
    pub issuer: String,
    pub knobs: Arc<Mutex<Knobs>>,
    key: SigningKey,
}

impl MockProvider {
    pub async fn start() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let issuer = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        // A fixed scalar: a test key, never a secret, and no randomness needed.
        let key = SigningKey::from_slice(&[0x42; 32]).unwrap();
        let knobs = Arc::new(Mutex::new(Knobs::default()));
        let shared = Shared {
            issuer: issuer.clone(),
            knobs: Arc::clone(&knobs),
            jwk: jwk(&key, KID),
        };
        let router = Router::new()
            .route("/.well-known/openid-configuration", get(discovery))
            .route("/keys", get(keys))
            .route("/token", post(token))
            .route("/userinfo", get(userinfo))
            .with_state(shared);
        tokio::spawn(async move {
            axum::serve(listener, router).await.unwrap();
        });
        Self { issuer, knobs, key }
    }

    /// Registers a code, as the provider does when the person signs in.
    pub fn issue(&self, code: &str, grant: Grant) {
        self.knobs
            .lock()
            .unwrap()
            .codes
            .insert(code.to_owned(), grant);
    }

    pub fn token_requests(&self) -> usize {
        self.knobs.lock().unwrap().token_requests
    }

    /// A JWS over `claims` with `header`: signed with the provider's key when
    /// the header says ES256, with the client secret as an HMAC key when it
    /// says HS256 — a real one, so the server's refusal is about the
    /// algorithm and not about a bad signature — and unsigned for `none`.
    pub fn sign(&self, header: Value, claims: &Value) -> String {
        let signing_input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        );
        let signature = if header["alg"] == "ES256" {
            let signature: Signature = self.key.sign(signing_input.as_bytes());
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        } else if header["alg"] == "HS256" {
            URL_SAFE_NO_PAD.encode(hmac_sha256(
                CLIENT_SECRET.as_bytes(),
                signing_input.as_bytes(),
            ))
        } else {
            String::new()
        };
        format!("{signing_input}.{signature}")
    }

    /// An ID token signed as the provider signs them.
    pub fn id_token(&self, claims: &Value) -> String {
        self.sign(json!({"alg": "ES256", "typ": "JWT", "kid": KID}), claims)
    }
}

/// HMAC-SHA256 (RFC 2104), written out: a few lines, and no crate added for a
/// test.
fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut block = [0u8; 64];
    block[..key.len()].copy_from_slice(key);
    let pad = |byte: u8| block.map(|value| value ^ byte);
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

#[derive(Clone)]
struct Shared {
    issuer: String,
    knobs: Arc<Mutex<Knobs>>,
    jwk: Value,
}

fn jwk(key: &SigningKey, kid: &str) -> Value {
    let point = key.verifying_key().to_sec1_point(false);
    let bytes = point.as_bytes();
    json!({
        "kty": "EC",
        "crv": "P-256",
        "x": URL_SAFE_NO_PAD.encode(&bytes[1..33]),
        "y": URL_SAFE_NO_PAD.encode(&bytes[33..65]),
        "kid": kid,
        "use": "sig",
        "alg": "ES256"
    })
}

async fn discovery(State(shared): State<Shared>) -> Json<Value> {
    let issuer = &shared.issuer;
    let mut document = json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/authorize"),
        "token_endpoint": format!("{issuer}/token"),
        "userinfo_endpoint": format!("{issuer}/userinfo"),
        "jwks_uri": format!("{issuer}/keys"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["ES256", "RS256", "HS256"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post"]
    });
    let overrides = shared.knobs.lock().unwrap().discovery.clone();
    for (name, value) in overrides {
        document[name] = value;
    }
    Json(document)
}

async fn keys(State(shared): State<Shared>) -> Json<Value> {
    shared.knobs.lock().unwrap().keys_fetches += 1;
    Json(json!({ "keys": [shared.jwk] }))
}

async fn token(
    State(shared): State<Shared>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let mut knobs = shared.knobs.lock().unwrap();
    knobs.token_requests += 1;
    if knobs.stall_token_body {
        let never = futures_util::stream::pending::<Result<axum::body::Bytes, std::io::Error>>();
        return Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "application/json")
            .body(axum::body::Body::from_stream(never))
            .unwrap();
    }
    let basic = format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!(
            "{CLIENT_ID}:{}",
            url::form_urlencoded::byte_serialize(CLIENT_SECRET.as_bytes()).collect::<String>()
        ))
    );
    let authenticated = if headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        == Some(basic.as_str())
    {
        knobs.client_auth.push("basic");
        true
    } else if form.get("client_id").map(String::as_str) == Some(CLIENT_ID)
        && form.get("client_secret").map(String::as_str) == Some(CLIENT_SECRET)
    {
        knobs.client_auth.push("post");
        true
    } else {
        false
    };
    if !authenticated {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "invalid_client"})),
        )
            .into_response();
    }
    let refused = (
        StatusCode::BAD_REQUEST,
        Json(json!({"error": "invalid_grant"})),
    )
        .into_response();
    if form.get("grant_type").map(String::as_str) != Some("authorization_code") {
        return refused;
    }
    // A code is spent by its first presentation, whatever follows.
    let Some(grant) = form.get("code").and_then(|code| knobs.codes.remove(code)) else {
        return refused;
    };
    let Some(verifier) = form.get("code_verifier") else {
        return refused;
    };
    if waveflow_server::auth::oauth::challenge_for(verifier) != grant.challenge {
        return refused;
    }
    // The access token is what userinfo answers for.
    knobs
        .codes
        .insert(format!("userinfo:{}", grant.access_token), grant.clone());
    Json(json!({
        "access_token": grant.access_token,
        "token_type": "Bearer",
        "expires_in": 300,
        "id_token": grant.id_token
    }))
    .into_response()
}

async fn userinfo(State(shared): State<Shared>, headers: HeaderMap) -> Response {
    let knobs = shared.knobs.lock().unwrap();
    let grant = headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .and_then(|token| knobs.codes.get(&format!("userinfo:{token}")));
    match grant {
        Some(grant) => Json(grant.userinfo.clone()).into_response(),
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}
