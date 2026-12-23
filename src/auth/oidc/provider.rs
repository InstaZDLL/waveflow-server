//! What is asked of the provider, and what is checked of its answers (RFC-031
//! decision 10).

use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use openidconnect::core::{
    CoreIdToken, CoreIdTokenVerifier, CoreJsonWebKeySet, CoreJwsSigningAlgorithm,
};
use openidconnect::{ClientId, IssuerUrl, Nonce};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::config::{is_loopback, OidcSettings, TokenAuthMethod};
use crate::remote::outbound::{read_bounded_body, MAX_ANSWER_BYTES};

/// How long a discovery document is used before it is fetched again.
const DISCOVERY_TTL: Duration = Duration::from_secs(60 * 60);

/// The least time between two fetches of the keys, so that a stream of
/// forged `kid`s is not a stream of requests to the provider.
const KEYS_REFETCH_FLOOR: Duration = Duration::from_secs(60);

/// Whether `instant` is at or before `limit`, compared as the library's own
/// instants. The clock is brought to the claim's type and never the claim to
/// the clock's: a provider may sign an `iat` further out than a system clock
/// can hold, and that must read as too late, not fail the conversion.
fn no_later_than<T: PartialOrd + From<SystemTime>>(instant: &T, limit: SystemTime) -> bool {
    *instant <= T::from(limit)
}

/// How far the provider's clock and this server's may disagree.
const CLOCK_LEEWAY: Duration = Duration::from_secs(60);

/// The asymmetric algorithms an ID token may be signed with. `none` and the
/// HMAC family are never among them: a symmetric token is keyed with the
/// client secret, and accepting both kinds is how algorithm confusion happens.
const ASYMMETRIC: [(&str, CoreJwsSigningAlgorithm); 4] = [
    ("RS256", CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256),
    ("PS256", CoreJwsSigningAlgorithm::RsaSsaPssSha256),
    ("ES256", CoreJwsSigningAlgorithm::EcdsaP256Sha256),
    ("EdDSA", CoreJwsSigningAlgorithm::EdDsa),
];

/// Why the provider's part of a sign-in failed. The reason is for the `warn`
/// line and nothing else: it never carries a value from the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The provider could not be reached, or answered something unusable:
    /// `oidc_unavailable`.
    Unavailable(&'static str),
    /// The token endpoint refused the code: `oidc_failed`, and the limiter
    /// slot is kept, since that is what an invented code produces.
    Refused,
    /// An answer did not check out: `oidc_failed`.
    Invalid(&'static str),
}

/// The discovery document, as far as this server reads it.
#[derive(Deserialize)]
struct Document {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    #[serde(default)]
    userinfo_endpoint: Option<String>,
    jwks_uri: String,
    #[serde(default)]
    end_session_endpoint: Option<String>,
    #[serde(default)]
    id_token_signing_alg_values_supported: Vec<String>,
    #[serde(default)]
    token_endpoint_auth_methods_supported: Option<Vec<String>>,
}

/// A discovery document that checked out.
#[derive(Debug, Clone)]
pub struct Discovery {
    pub authorization_endpoint: url::Url,
    pub token_endpoint: url::Url,
    pub userinfo_endpoint: Option<url::Url>,
    pub jwks_uri: url::Url,
    pub algorithms: Vec<CoreJwsSigningAlgorithm>,
    /// Where a sign-out of the provider goes (RP-Initiated Logout 1.0), when
    /// the provider publishes one (RFC-031 decision 13).
    pub end_session_endpoint: Option<url::Url>,
}

/// What the provider vouched for, once every check passed.
#[derive(Debug, Clone)]
pub struct Vouched {
    pub subject: String,
    /// The ID token's claims, completed — never replaced — by userinfo's.
    pub claims: Map<String, Value>,
    /// The ID token as the provider sent it, for naming the session when
    /// signing out of the provider (RFC-031 decision 13).
    pub id_token: RawIdToken,
}

/// An ID token as it came, verified. Its `Debug` names nothing of it: it
/// carries the person's claims and opens nothing on its own, but a log line
/// is the last place it belongs.
#[derive(Clone)]
pub struct RawIdToken(String);

impl RawIdToken {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for RawIdToken {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RawIdToken(<redacted>)")
    }
}

/// An OAuth error answer (RFC 6749 §5.2), as far as this server reads it.
#[derive(Deserialize)]
struct ErrorAnswer {
    error: String,
}

/// The most of an error answer read: its `error` is a short code.
const ERROR_ANSWER_BYTES: usize = 16 * 1024;

#[derive(Deserialize)]
struct TokenAnswer {
    id_token: Option<String>,
    access_token: Option<String>,
}

struct Keys {
    /// The last set fetched, with the address it came from: a set is only
    /// ever used for the `jwks_uri` that served it.
    set: Option<(url::Url, Arc<CoreJsonWebKeySet>)>,
    /// When a fetch was last tried and from where, whether or not it
    /// succeeded, so a failing keys endpoint is not asked again on every
    /// token either.
    attempted: Option<(url::Url, Instant)>,
}

pub struct Provider {
    settings: OidcSettings,
    http: reqwest::Client,
    timeout: Duration,
    discovery: tokio::sync::Mutex<Option<(Instant, Arc<Discovery>)>>,
    keys: tokio::sync::Mutex<Keys>,
}

impl Provider {
    pub fn new(settings: OidcSettings, timeout: Duration) -> Result<Self, reqwest::Error> {
        Ok(Self {
            settings,
            http: crate::remote::outbound::client(timeout)?,
            timeout,
            discovery: tokio::sync::Mutex::new(None),
            keys: tokio::sync::Mutex::new(Keys {
                set: None,
                attempted: None,
            }),
        })
    }

    pub fn settings(&self) -> &OidcSettings {
        &self.settings
    }

    /// The discovery document, fetched on first use and then every hour. The
    /// boot never reaches the provider: one that is down must not keep the
    /// server from starting.
    pub async fn discovery(&self) -> Result<Arc<Discovery>, Failure> {
        let mut cached = self.discovery.lock().await;
        if let Some((fetched_at, discovery)) = cached.as_ref() {
            if fetched_at.elapsed() < DISCOVERY_TTL {
                return Ok(Arc::clone(discovery));
            }
        }
        let discovery = Arc::new(self.fetch_discovery().await?);
        *cached = Some((Instant::now(), Arc::clone(&discovery)));
        Ok(discovery)
    }

    async fn fetch_discovery(&self) -> Result<Discovery, Failure> {
        // One trailing slash of the issuer comes off first, so a tenant issuer
        // ending in `/` is not asked for `//.well-known/…` (Discovery §4); the
        // issuer itself is compared as typed.
        let address = format!(
            "{}/.well-known/openid-configuration",
            self.settings
                .issuer
                .strip_suffix('/')
                .unwrap_or(&self.settings.issuer)
        );
        let document: Document = self.get_json(&address, None).await?;
        if document.issuer != self.settings.issuer {
            return Err(Failure::Unavailable(
                "the discovery document names another issuer",
            ));
        }
        let issuer = url::Url::parse(&self.settings.issuer)
            .map_err(|_| Failure::Unavailable("the issuer is not a URL"))?;
        let endpoint = |value: &str, field: &'static str| -> Result<url::Url, Failure> {
            url::Url::parse(value)
                .ok()
                .filter(|url| endpoint_allowed(&issuer, url))
                .ok_or(Failure::Unavailable(field))
        };
        let discovery = Discovery {
            authorization_endpoint: endpoint(
                &document.authorization_endpoint,
                "the authorization endpoint is not https",
            )?,
            token_endpoint: endpoint(&document.token_endpoint, "the token endpoint is not https")?,
            userinfo_endpoint: document
                .userinfo_endpoint
                .as_deref()
                .map(|value| endpoint(value, "the userinfo endpoint is not https"))
                .transpose()?,
            jwks_uri: endpoint(&document.jwks_uri, "the keys endpoint is not https")?,
            algorithms: allowed_algorithms(&document.id_token_signing_alg_values_supported),
            end_session_endpoint: document
                .end_session_endpoint
                .as_deref()
                .map(|value| endpoint(value, "the end session endpoint is not https"))
                .transpose()?,
        };
        if let Some(methods) = document.token_endpoint_auth_methods_supported {
            let chosen = self.settings.token_auth_method.as_str();
            if !methods.iter().any(|method| method == chosen) {
                tracing::warn!(
                    method = chosen,
                    offered = ?methods,
                    "the provider does not list the token endpoint method WAVEFLOW_OIDC_TOKEN_AUTH_METHOD names; trying it anyway"
                );
            }
        }
        Ok(discovery)
    }

    /// The keys, from cache unless `refetch` asks for fresh ones and the last
    /// attempt to fetch them is more than a minute old. A set fetched from
    /// another `jwks_uri` than the document now names is no cache at all.
    /// A failed fetch keeps the set already held; with none held for this
    /// address, the provider is not asked again within the minute, and the
    /// sign-in is told the keys are unavailable.
    pub(super) async fn keys(
        &self,
        discovery: &Discovery,
        refetch: bool,
    ) -> Result<Arc<CoreJsonWebKeySet>, Failure> {
        let mut keys = self.keys.lock().await;
        let recent = keys.attempted.as_ref().is_some_and(|(uri, attempted_at)| {
            *uri == discovery.jwks_uri && attempted_at.elapsed() < KEYS_REFETCH_FLOOR
        });
        match keys.set.as_ref() {
            Some((uri, set)) if *uri == discovery.jwks_uri && (!refetch || recent) => {
                return Ok(Arc::clone(set));
            }
            _ if recent => {
                return Err(Failure::Unavailable(
                    "the keys could not be fetched a moment ago",
                ));
            }
            _ => {}
        }
        keys.attempted = Some((discovery.jwks_uri.clone(), Instant::now()));
        let set: CoreJsonWebKeySet = self.get_json(discovery.jwks_uri.as_str(), None).await?;
        let set = Arc::new(set);
        keys.set = Some((discovery.jwks_uri.clone(), Arc::clone(&set)));
        Ok(set)
    }

    /// Moves the last attempt to fetch the keys back by `by`, as if that much
    /// time had passed.
    #[cfg(test)]
    pub(super) async fn age_keys_attempt(&self, by: Duration) {
        let mut keys = self.keys.lock().await;
        keys.attempted = keys
            .attempted
            .take()
            .and_then(|(uri, at)| Some((uri, at.checked_sub(by)?)));
    }

    /// The provider's authorization address for one attempt.
    pub fn authorization_url(
        &self,
        discovery: &Discovery,
        state: &str,
        nonce: &str,
        challenge: &str,
    ) -> String {
        let mut url = discovery.authorization_endpoint.clone();
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &self.settings.client_id)
            .append_pair("redirect_uri", &self.settings.redirect_uri)
            .append_pair("scope", &self.settings.scopes.join(" "))
            .append_pair("state", state)
            .append_pair("nonce", nonce)
            .append_pair("code_challenge", challenge)
            .append_pair("code_challenge_method", "S256");
        url.to_string()
    }

    /// Redeems the code, checks the ID token, and completes its claims with
    /// userinfo's.
    pub async fn vouch(
        &self,
        discovery: &Discovery,
        code: &str,
        verifier: &str,
        nonce: &str,
    ) -> Result<Vouched, Failure> {
        let answer = self.exchange(discovery, code, verifier).await?;
        let raw = answer
            .id_token
            .ok_or(Failure::Invalid("the token answer carries no ID token"))?;
        let (subject, mut claims) = self.verify(discovery, &raw, nonce).await?;
        if let (Some(endpoint), Some(access_token)) =
            (&discovery.userinfo_endpoint, answer.access_token)
        {
            let extra: Map<String, Value> = self
                .get_json(endpoint.as_str(), Some(&access_token))
                .await?;
            // Core §5.3.2: a userinfo answer about someone else is refused.
            if extra.get("sub").and_then(Value::as_str) != Some(subject.as_str()) {
                return Err(Failure::Invalid("userinfo names another subject"));
            }
            for (name, value) in extra {
                claims.entry(name).or_insert(value);
            }
        }
        Ok(Vouched {
            subject,
            claims,
            id_token: RawIdToken(raw),
        })
    }

    async fn exchange(
        &self,
        discovery: &Discovery,
        code: &str,
        verifier: &str,
    ) -> Result<TokenAnswer, Failure> {
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", self.settings.redirect_uri.as_str()),
            ("code_verifier", verifier),
        ];
        let mut request = self.http.post(discovery.token_endpoint.clone());
        match self.settings.token_auth_method {
            // RFC 6749 §2.3.1: each half form-encoded before the Basic pair.
            TokenAuthMethod::ClientSecretBasic => {
                let encode = |value: &str| {
                    url::form_urlencoded::byte_serialize(value.as_bytes()).collect::<String>()
                };
                request = request.basic_auth(
                    encode(&self.settings.client_id),
                    Some(encode(&self.settings.client_secret)),
                );
            }
            TokenAuthMethod::ClientSecretPost => {
                form.push(("client_id", self.settings.client_id.as_str()));
                form.push(("client_secret", self.settings.client_secret.as_str()));
            }
        }
        // One deadline for the answer's headers and its body together: a
        // provider that sends headers and then stalls must not hold the
        // sign-in past it.
        let body = tokio::time::timeout(self.timeout, async {
            let response = request
                .header("accept", "application/json")
                .form(&form)
                .send()
                .await
                .map_err(|_| Failure::Unavailable("the token endpoint could not be reached"))?;
            let status = response.status();
            if status.is_client_error() {
                // Not retried: the provider spends a code on its first
                // presentation, as this server does.
                //
                // `invalid_client` refuses this server's own credentials,
                // which no caller can cause: a wrong secret or method is the
                // operator's to fix, so it is said as unavailable and the
                // caller's slot goes back. Any other refusal — `invalid_grant`
                // above all — is what an invented code produces. The body is
                // read only for its `error`, and never logged.
                let error = read_bounded_body(response, ERROR_ANSWER_BYTES)
                    .await
                    .ok()
                    .and_then(|body| serde_json::from_slice::<ErrorAnswer>(&body).ok())
                    .map(|answer| answer.error);
                return Err(if error.as_deref() == Some("invalid_client") {
                    Failure::Unavailable(
                        "the token endpoint refused this server's client credentials",
                    )
                } else {
                    Failure::Refused
                });
            }
            if !status.is_success() {
                return Err(Failure::Unavailable("the token endpoint answered an error"));
            }
            read_bounded_body(response, MAX_ANSWER_BYTES)
                .await
                .map_err(|_| Failure::Unavailable("the token answer could not be read"))
        })
        .await
        .map_err(|_| Failure::Unavailable("the token endpoint did not answer in time"))??;
        serde_json::from_slice(&body)
            .map_err(|_| Failure::Unavailable("the token answer is not JSON"))
    }

    /// Checks the ID token: its signature through the provider's keys, an
    /// asymmetric algorithm, `iss`, `aud` naming this client alone, `azp`,
    /// `exp` and `iat` with a minute of leeway, and `nonce`.
    async fn verify(
        &self,
        discovery: &Discovery,
        raw: &str,
        nonce: &str,
    ) -> Result<(String, Map<String, Value>), Failure> {
        let token: CoreIdToken = raw
            .parse()
            .map_err(|_| Failure::Invalid(unreadable_id_token(raw)))?;
        let issuer = IssuerUrl::new(self.settings.issuer.clone())
            .map_err(|_| Failure::Unavailable("the issuer is not a URL"))?;
        let nonce = Nonce::new(nonce.to_owned());
        // Fetched once more, at most, when the signature does not verify: a
        // key the provider has just rotated in is not yet in the cache.
        for refetch in [false, true] {
            let keys = self.keys(discovery, refetch).await?;
            // A public client's verifier: no client secret is handed to it, so
            // an HMAC-signed token has nothing to verify against and fails.
            let verifier = CoreIdTokenVerifier::new_public_client(
                ClientId::new(self.settings.client_id.clone()),
                issuer.clone(),
                (*keys).clone(),
            )
            .set_allowed_algs(discovery.algorithms.clone())
            // `exp` must be ahead of the clock less a minute.
            // The library's instants are `chrono`'s, which this crate no
            // longer names: they are made from the system clock, through the
            // conversion `chrono` gives.
            .set_time_fn(|| (SystemTime::now() - CLOCK_LEEWAY).into())
            .set_issue_time_verifier_fn(|issued| {
                if no_later_than(&issued, SystemTime::now() + CLOCK_LEEWAY) {
                    Ok(())
                } else {
                    Err("issued in the future".to_owned())
                }
            });
            // The default refuses every audience but this client's, which is
            // what Core §3.1.3.7 asks of a client that trusts no other.
            match token.claims(&verifier, &nonce) {
                Ok(claims) => {
                    if claims
                        .authorized_party()
                        .is_some_and(|party| party.as_str() != self.settings.client_id)
                    {
                        return Err(Failure::Invalid("azp names another client"));
                    }
                    let subject = claims.subject().as_str().to_owned();
                    if subject.is_empty() || subject.len() > 255 {
                        return Err(Failure::Invalid("the subject is empty or too long"));
                    }
                    return Ok((subject, payload(raw)?));
                }
                Err(openidconnect::ClaimsVerificationError::SignatureVerification(_))
                    if !refetch =>
                {
                    continue
                }
                Err(_) => return Err(Failure::Invalid("the ID token did not verify")),
            }
        }
        Err(Failure::Invalid("the ID token did not verify"))
    }

    async fn get_json<T: serde::de::DeserializeOwned>(
        &self,
        address: &str,
        bearer: Option<&str>,
    ) -> Result<T, Failure> {
        let mut request = self.http.get(address).header("accept", "application/json");
        if let Some(bearer) = bearer {
            request = request.bearer_auth(bearer);
        }
        // Headers and body under one deadline, as for the token request.
        let body = tokio::time::timeout(self.timeout, async {
            let response = request
                .send()
                .await
                .map_err(|_| Failure::Unavailable("the provider could not be reached"))?;
            if !response.status().is_success() {
                return Err(Failure::Unavailable("the provider answered an error"));
            }
            read_bounded_body(response, MAX_ANSWER_BYTES)
                .await
                .map_err(|_| Failure::Unavailable("the provider's answer could not be read"))
        })
        .await
        .map_err(|_| Failure::Unavailable("the provider did not answer in time"))??;
        serde_json::from_slice(&body)
            .map_err(|_| Failure::Unavailable("the provider's answer is not the JSON expected"))
    }
}

/// Whether an address the discovery document names may be used: `https`, or
/// `http` only beside an `http` issuer on a loopback host and only on a
/// loopback host itself — a provider run on the same machine for a trial, and
/// nothing else. An `https` issuer whose document names an `http` endpoint,
/// even a loopback one, is refused: a document fetched over TLS may still send
/// the browser, the code or the secret somewhere in clear text.
pub(super) fn endpoint_allowed(issuer: &url::Url, endpoint: &url::Url) -> bool {
    match endpoint.scheme() {
        "https" => true,
        "http" => issuer.scheme() == "http" && is_loopback(issuer) && is_loopback(endpoint),
        _ => false,
    }
}

/// The asymmetric algorithms the document lists, or all four when it lists
/// none.
pub(super) fn allowed_algorithms(listed: &[String]) -> Vec<CoreJwsSigningAlgorithm> {
    let allowed: Vec<_> = ASYMMETRIC
        .iter()
        .filter(|(name, _)| listed.is_empty() || listed.iter().any(|listed| listed == name))
        .map(|(_, algorithm)| algorithm.clone())
        .collect();
    allowed
}

/// Why an ID token could not even be parsed, said so the operator can act.
///
/// A JWE has five segments and a header naming its content encryption,
/// `enc` (RFC 7516 §4.1.2); both are asked, so five segments of anything else
/// are not called encrypted. A provider encrypts its ID tokens when an
/// encryption key is set on its side (Authentik's *Encryption Key*). This
/// server reads signed tokens only, so the fix is in the provider's settings,
/// and the log says where — "cannot be read" sent an operator looking at this
/// server instead.
pub(super) fn unreadable_id_token(raw: &str) -> &'static str {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let segments: Vec<&str> = raw.split('.').collect();
    let encrypted = segments.len() == 5
        && URL_SAFE_NO_PAD
            .decode(segments[0].trim_end_matches('='))
            .ok()
            .and_then(|header| serde_json::from_slice::<Map<String, Value>>(&header).ok())
            .is_some_and(|header| header.get("enc").is_some_and(Value::is_string));
    if encrypted {
        "the ID token is encrypted (a JWE): this server reads signed ID tokens only, so turn off the provider's encryption of ID tokens"
    } else {
        "the ID token cannot be read"
    }
}

/// The claims of a token whose signature has been verified, read whole, so a
/// claim named in the settings — the username, the groups — is found whatever
/// it is called.
fn payload(raw: &str) -> Result<Map<String, Value>, Failure> {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    let middle = raw
        .split('.')
        .nth(1)
        .ok_or(Failure::Invalid("the ID token cannot be read"))?;
    let bytes = URL_SAFE_NO_PAD
        .decode(middle.trim_end_matches('='))
        .map_err(|_| Failure::Invalid("the ID token cannot be read"))?;
    serde_json::from_slice(&bytes).map_err(|_| Failure::Invalid("the ID token cannot be read"))
}
