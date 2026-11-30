//! The sealed attempt the browser holds between `start` and `complete`, and
//! the address it returns to (RFC-031 decision 3).

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Serialize};

use crate::auth::security::{self, SecretBox};

/// What no other sealed value starts with, so nothing sealed for another
/// purpose — a stream ticket, a Subsonic password — opens as an attempt.
const KIND: &[u8] = b"waveflow/oidc-attempt/v1\0";

/// How long an attempt may take, from `start` to `complete`.
pub const ATTEMPT_TTL_MS: i64 = 10 * 60 * 1_000;

/// The longest return address an attempt carries. A desktop's `/authorize?…`
/// is a few hundred bytes; this leaves the sealed attempt, with every other
/// field at its largest, well under the size [`Attempt::open`] accepts, so
/// `start` never hands out a `flow` that `complete` would refuse.
pub const MAX_RETURN_TO_BYTES: usize = 2 * 1024;

/// The largest `flow` [`Attempt::open`] reads.
pub const MAX_FLOW_BYTES: usize = 8 * 1024;

/// What an attempt is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    SignIn,
    /// Linking the identity that comes back to an account (decision 5).
    Link(LinkTarget),
    /// Making the first administrator of the identity that comes back
    /// (decision 7). The setup token was checked at `start`; the gate is
    /// asked again at `complete`.
    Setup,
}

/// Which account a link is for, and what proves the right to make it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkTarget {
    /// The owner, signed in: the link is made only if this session is still
    /// live and still the account's when the provider answers.
    Session {
        session_id: uuid::Uuid,
        user_id: uuid::Uuid,
    },
    /// An administrator's invitation, by the SHA-256 of its secret
    /// (base64url): spent when the provider has answered for an identity,
    /// whatever the link's outcome.
    Invitation { token_hash: String },
}

/// One attempt, as sealed into `flow`. The browser holds it and can neither
/// read it nor change it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attempt {
    pub purpose: Purpose,
    pub state: String,
    pub nonce: String,
    /// The PKCE verifier. It never touches the disk.
    pub verifier: String,
    /// SHA-256 of the binding the page keeps beside `flow`, base64url.
    pub binding_hash: String,
    pub device_name: String,
    /// An absolute URL on the public origin, already checked.
    pub return_to: String,
    pub expires_at: i64,
}

impl Attempt {
    /// Seals the attempt under the instance key: `base64url(nonce ‖ ciphertext)`.
    pub fn seal(&self, secret_box: &SecretBox) -> Result<String, security::SecurityError> {
        let mut plaintext = KIND.to_vec();
        plaintext.extend(serde_json::to_vec(self).map_err(|_| security::SecurityError::Encrypt)?);
        let sealed = secret_box.encrypt(&plaintext)?;
        let mut bytes = sealed.nonce.to_vec();
        bytes.extend(sealed.ciphertext);
        Ok(URL_SAFE_NO_PAD.encode(bytes))
    }

    /// Opens `flow`, or nothing: a value that does not decode, does not open,
    /// was sealed for something else, or has expired gives `None`, and the
    /// caller cannot tell those apart, which is the point.
    pub fn open(flow: &str, secret_box: &SecretBox, now_ms: i64) -> Option<Self> {
        // A sealed attempt is a few hundred bytes. Anything far larger is not
        // one, and is refused before it is decoded.
        if flow.len() > MAX_FLOW_BYTES {
            return None;
        }
        let bytes = URL_SAFE_NO_PAD.decode(flow).ok()?;
        if bytes.len() <= security::NONCE_BYTES {
            return None;
        }
        let (nonce, ciphertext) = bytes.split_at(security::NONCE_BYTES);
        let plaintext = secret_box.decrypt(nonce, ciphertext).ok()?;
        let payload = plaintext.strip_prefix(KIND)?;
        let attempt: Self = serde_json::from_slice(payload).ok()?;
        (attempt.expires_at > now_ms).then_some(attempt)
    }

    /// Whether `binding` is the one this attempt was started with, compared in
    /// constant time.
    pub fn binds(&self, binding: &str) -> bool {
        security::constant_time_bytes_eq(
            binding_hash(binding).as_bytes(),
            self.binding_hash.as_bytes(),
        )
    }

    /// Whether `state` is this attempt's, compared in constant time.
    pub fn has_state(&self, state: &str) -> bool {
        security::constant_time_bytes_eq(state.as_bytes(), self.state.as_bytes())
    }
}

/// The SHA-256 of a binding, as the attempt keeps it.
pub fn binding_hash(binding: &str) -> String {
    URL_SAFE_NO_PAD.encode(security::token_hash(binding))
}

/// Where a completed sign-in goes: an absolute URL on the public origin.
///
/// A value holding any control character is refused outright, since a browser
/// removes tabs and line breaks from a URL before resolving it and `/\t/evil`
/// would become `//evil`. What is left is resolved against the public URL and
/// kept only if it stays on that origin; the **absolute** result is what is
/// returned, never its path alone, because `/a/..//evil` resolves on the public
/// origin to the path `//evil`, which used again as a relative reference names
/// another host. A result longer than [`MAX_RETURN_TO_BYTES`] is not carried
/// either. Anything else becomes the public URL's root.
pub fn resolve_return_to(public_url: &str, value: Option<&str>) -> String {
    let Ok(base) = url::Url::parse(public_url) else {
        return public_url.to_owned();
    };
    let root = base
        .join("/")
        .map(|root| root.to_string())
        .unwrap_or_else(|_| public_url.to_owned());
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return root;
    };
    if value.chars().any(|character| character.is_control()) || !value.starts_with('/') {
        return root;
    }
    match base.join(value) {
        Ok(resolved)
            if resolved.origin() == base.origin()
                && resolved.as_str().len() <= MAX_RETURN_TO_BYTES =>
        {
            resolved.to_string()
        }
        _ => root,
    }
}
