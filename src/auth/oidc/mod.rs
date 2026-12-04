//! Signing in through an OpenID Connect provider (RFC-031).
//!
//! The server is a relying party using the Authorization Code flow as a
//! confidential client, with PKCE, `state` and `nonce` besides. The attempt
//! between `start` and `complete` is sealed and held by the browser, in the
//! tab's `sessionStorage`, so there is nothing on the server for a stranger to
//! fill; what the server keeps is the set of `state`s already presented.
//!
//! This module answers who the provider vouches for. Which account that is,
//! and the session, are the domain services' and the handler's.

mod attempt;
pub mod end_session;
mod provider;
mod spent;

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;

pub use attempt::{resolve_return_to, Attempt, LinkTarget, Purpose, ATTEMPT_TTL_MS};
pub use provider::{Discovery, Failure, RawIdToken, Vouched};
pub use spent::{Unreserved, MAX_SPENT_STATES};

use crate::auth::security::{self, SecretBox};
use crate::auth::sign_in::{Refusal as Tally, SignInGuard, Surface};
use crate::config::OidcSettings;

/// The account key the limiter counts provider round trips under. A username
/// is letters, digits, `-`, `_` and `.` only, so no account can share it.
const LIMITER_KEY: &str = "*oidc";

/// What a sign-in through the provider was refused for: one code each, from a
/// fixed list, and nothing the provider wrote (RFC-031 decision 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Discovery, the token request, the keys or userinfo failed.
    Unavailable,
    /// The provider answered `access_denied`.
    Cancelled,
    /// The attempt, its binding, the `state`, the ID token or userinfo did
    /// not check out, or the provider refused the code or answered another
    /// error.
    Failed,
    /// `WAVEFLOW_OIDC_ALLOWED_GROUPS` lists none of the person's groups.
    NotAllowed,
    /// No account is linked and none could be created, or the linked one is
    /// disabled. One code for all of them, so it never confirms that a given
    /// account exists.
    AccountUnavailable,
    /// A link was asked for, and the identity or the account is already
    /// linked.
    LinkConflict,
    /// A setup through the provider came back after the instance was set up,
    /// by this attempt's race or another way: it created nothing.
    SetupClosed,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Self::Unavailable => "oidc_unavailable",
            Self::Cancelled => "oidc_cancelled",
            Self::Failed => "oidc_failed",
            Self::NotAllowed => "oidc_not_allowed",
            Self::AccountUnavailable => "oidc_account_unavailable",
            Self::LinkConflict => "oidc_link_conflict",
            Self::SetupClosed => "oidc_setup_closed",
        }
    }
}

/// What `start` hands the page.
#[derive(Debug, Clone)]
pub struct Started {
    pub redirect_to: String,
    pub state: String,
    pub flow: String,
    pub binding: String,
    pub expires_at: i64,
}

/// What `complete` is handed by the page.
#[derive(Debug, Clone, Copy)]
pub struct Completion<'a> {
    pub flow: &'a str,
    pub binding: &'a str,
    pub state: &'a str,
    /// The code the provider brought back, or none when it brought an error.
    pub code: Option<&'a str>,
    /// The provider's `error`, when it sent one.
    pub error: Option<&'a str>,
}

/// Who the provider vouched for, and what for.
#[derive(Debug, Clone)]
pub struct Completed {
    pub purpose: Purpose,
    pub device_name: String,
    pub return_to: String,
    /// The verified ID token, kept beside the session only while
    /// `WAVEFLOW_OIDC_END_SESSION` is on (RFC-031 decision 13).
    pub id_token: RawIdToken,
    pub identity: Identity,
}

/// What the provider answered, before `allowed_groups` is applied. The
/// attempt's purpose can be read, to spend what it carried; the identity is
/// reached only through [`Answered::admit`].
#[derive(Debug)]
#[must_use]
pub struct Answered {
    completed: Completed,
    admitted: bool,
}

impl Answered {
    pub fn purpose(&self) -> &Purpose {
        &self.completed.purpose
    }

    /// The completed attempt, or `NotAllowed` for an identity in none of the
    /// allowed groups.
    pub fn admit(self) -> Result<Completed, Refusal> {
        if self.admitted {
            return Ok(self.completed);
        }
        tracing::warn!(
            reason = "not in an allowed group",
            "an OIDC sign-in was refused"
        );
        Err(Refusal::NotAllowed)
    }
}

/// An identity, as the account resolution reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub issuer: String,
    pub subject: String,
    /// The username claim, when it is a string.
    pub username: Option<String>,
    /// The groups claim: an array of strings, or one string. Absent is empty.
    pub groups: Vec<String>,
}

pub struct OidcService {
    provider: provider::Provider,
    spent: spent::SpentStates,
    secret_box: Arc<SecretBox>,
    guard: Arc<SignInGuard>,
    public_url: String,
}

impl OidcService {
    pub fn new(
        settings: OidcSettings,
        public_url: String,
        secret_box: Arc<SecretBox>,
        guard: Arc<SignInGuard>,
        timeout: Duration,
    ) -> Result<Self, reqwest::Error> {
        Ok(Self {
            provider: provider::Provider::new(settings, timeout)?,
            spent: spent::SpentStates::default(),
            secret_box,
            guard,
            public_url,
        })
    }

    pub fn settings(&self) -> &OidcSettings {
        self.provider.settings()
    }

    /// Draws an attempt and the provider's address for it.
    pub async fn start(
        &self,
        purpose: Purpose,
        device_name: &str,
        return_to: Option<&str>,
        now_ms: i64,
    ) -> Result<Started, Refusal> {
        let discovery = self.provider.discovery().await.map_err(|failure| {
            log_failure(failure);
            Refusal::Unavailable
        })?;
        let state = security::random_token();
        let nonce = security::random_token();
        let verifier = security::random_token();
        let binding = security::random_token();
        let expires_at = now_ms + ATTEMPT_TTL_MS;
        let attempt = Attempt {
            purpose,
            state: state.clone(),
            nonce: nonce.clone(),
            binding_hash: attempt::binding_hash(&binding),
            verifier: verifier.clone(),
            device_name: device_name.to_owned(),
            return_to: resolve_return_to(&self.public_url, return_to),
            expires_at,
        };
        let flow = attempt
            .seal(&self.secret_box)
            .map_err(|_| Refusal::Unavailable)?;
        let redirect_to = self.provider.authorization_url(
            &discovery,
            &state,
            &nonce,
            &crate::auth::oauth::challenge_for(&verifier),
        );
        Ok(Started {
            redirect_to,
            state,
            flow,
            binding,
            expires_at,
        })
    }

    /// Checks the attempt, then asks the provider (RFC-031 decision 3):
    ///
    /// 1. the attempt opens, has not expired, and its `state` and binding are
    ///    the ones presented;
    /// 2. a slot in RFC-017's limiter, under the request's address and a key
    ///    of its own;
    /// 3. the `state` is reserved, atomically, and stays spent whatever
    ///    follows;
    /// 4. only then the token request.
    ///
    /// A call refused at 1 or 2 consumes nothing. What the provider vouched
    /// for is not yet admitted: `allowed_groups` is applied by
    /// [`Answered::admit`], so that the caller can first spend what the
    /// attempt carried, an invitation, whoever came back.
    pub async fn complete(
        &self,
        completion: Completion<'_>,
        address: &str,
        now_ms: i64,
    ) -> Result<Answered, Refusal> {
        let attempt = Attempt::open(completion.flow, &self.secret_box, now_ms)
            .filter(|attempt| {
                attempt.has_state(completion.state) && attempt.binds(completion.binding)
            })
            .ok_or_else(|| {
                // A stranger can produce as many of these as they like.
                tracing::debug!(
                    "an OIDC attempt that does not open, or that is not this one, was presented"
                );
                Refusal::Failed
            })?;

        if completion.error.is_none() && completion.code.is_none() {
            return Err(Refusal::Failed);
        }
        // The slot comes before the `state` is reserved on every path, the
        // provider's errors included: `start` is free, so without it anyone
        // could present attempt after attempt with an invented `error` and
        // fill the set of spent states, which then refuses every sign-in.
        let Ok(reservation) = self.guard.reserve(address, LIMITER_KEY) else {
            self.guard.note(Surface::Web, Tally::Throttled);
            return Err(Refusal::Failed);
        };

        if let Some(error) = completion.error {
            self.reserve(&attempt, now_ms)?;
            tracing::debug!("the provider answered an error to an OIDC sign-in");
            // The slot is kept: an error answered without the provider being
            // asked costs the caller what an invented code does.
            drop(reservation);
            return Err(if error == "access_denied" {
                Refusal::Cancelled
            } else {
                Refusal::Failed
            });
        }
        let Some(code) = completion.code else {
            return Err(Refusal::Failed);
        };
        self.reserve(&attempt, now_ms)?;

        let vouched = async {
            let discovery = self.provider.discovery().await?;
            self.provider
                .vouch(&discovery, code, &attempt.verifier, &attempt.nonce)
                .await
        }
        .await;
        let vouched = match vouched {
            Ok(vouched) => {
                reservation.release();
                vouched
            }
            Err(failure) => {
                log_failure(failure);
                return Err(match failure {
                    // The provider's fault, not the caller's: the slot goes back.
                    Failure::Unavailable(_) => {
                        reservation.release();
                        Refusal::Unavailable
                    }
                    // What an invented code produces: the slot is kept.
                    Failure::Refused | Failure::Invalid(_) => Refusal::Failed,
                });
            }
        };

        let settings = self.provider.settings();
        let id_token = vouched.id_token;
        let identity = Identity {
            issuer: settings.issuer.clone(),
            subject: vouched.subject,
            username: vouched
                .claims
                .get(&settings.username_claim)
                .and_then(Value::as_str)
                .map(str::to_owned),
            groups: groups_of(vouched.claims.get(&settings.groups_claim)),
        };
        let admitted = settings.allowed_groups.is_empty()
            || identity
                .groups
                .iter()
                .any(|group| settings.allowed_groups.contains(group));
        Ok(Answered {
            completed: Completed {
                purpose: attempt.purpose,
                device_name: attempt.device_name,
                return_to: attempt.return_to,
                id_token,
                identity,
            },
            admitted,
        })
    }

    /// Where to send the browser so the provider ends its own session too
    /// (OpenID Connect RP-Initiated Logout 1.0, RFC-031 decision 13): its
    /// `end_session_endpoint` with this client, the address to come back to
    /// and, when one was kept, the session's ID token as `id_token_hint`.
    ///
    /// `None` when the discovery document names no such endpoint, or cannot
    /// be fetched while no copy under an hour old is held. The endpoint itself
    /// is never contacted, so an address returned may still fail in the
    /// browser. The sign-out here has happened either way; when `None`, the
    /// provider's session is left as it was, and the log says why.
    pub async fn end_session_address(&self, id_token: Option<&str>) -> Option<String> {
        let discovery = match self.provider.discovery().await {
            Ok(discovery) => discovery,
            Err(failure) => {
                log_failure(failure);
                return None;
            }
        };
        let Some(mut address) = discovery.end_session_endpoint.clone() else {
            tracing::warn!(
                "WAVEFLOW_OIDC_END_SESSION is on, but the provider publishes no end_session_endpoint; signed out of WaveFlow only"
            );
            return None;
        };
        let settings = self.provider.settings();
        {
            let mut query = address.query_pairs_mut();
            query.append_pair("client_id", &settings.client_id);
            query.append_pair(
                "post_logout_redirect_uri",
                &settings.post_logout_redirect_uri,
            );
            if let Some(hint) = id_token {
                query.append_pair("id_token_hint", hint);
            }
        }
        Some(address.into())
    }

    fn reserve(&self, attempt: &Attempt, now_ms: i64) -> Result<(), Refusal> {
        self.spent
            .reserve(&attempt.state, attempt.expires_at, now_ms)
            .map_err(|unreserved| match unreserved {
                Unreserved::AlreadySpent => {
                    tracing::debug!("an OIDC attempt was presented twice");
                    Refusal::Failed
                }
                Unreserved::Full => {
                    tracing::warn!("the set of spent OIDC states is full; refusing new sign-ins until entries expire");
                    Refusal::Unavailable
                }
            })
    }
}

/// The groups claim: an array of strings or one string, compared exactly
/// later, case included. Anything else is no group at all.
pub fn groups_of(claim: Option<&Value>) -> Vec<String> {
    match claim {
        Some(Value::String(group)) => vec![group.clone()],
        Some(Value::Array(groups)) => groups
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    }
}

/// One `warn` line naming the reason, never a value from the answer: a failure
/// after the provider was reached takes a real round trip to cause, and an
/// operator needs to know of it.
fn log_failure(failure: Failure) {
    match failure {
        Failure::Unavailable(reason) => tracing::warn!(reason, "the OIDC provider is unavailable"),
        Failure::Refused => tracing::warn!(
            reason = "the token endpoint refused the code",
            "an OIDC sign-in failed"
        ),
        Failure::Invalid(reason) => tracing::warn!(reason, "an OIDC sign-in failed"),
    }
}

#[cfg(test)]
mod tests;
