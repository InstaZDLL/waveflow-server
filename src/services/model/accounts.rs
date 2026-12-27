//! Accounts as the services hand them out: users, the stored Subsonic
//! credential, a native client's authorization request, and the credential
//! asking for an API token.

use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    auth::security::EncryptedSecret,
    storage::database::{AccountRecord, AccountRole},
};

pub struct SubsonicCredentialRecord {
    pub account: AccountRecord,
    pub encrypted_password: EncryptedSecret,
}

/// Inputs for a native client's authorization request.
#[derive(Debug, Clone, Copy)]
pub struct AuthorizationRequest<'a> {
    pub client_id: &'a str,
    pub redirect_uri: &'a str,
    pub code_challenge: &'a str,
    pub code_challenge_method: &'a str,
    pub device_name: &'a str,
    pub state: Option<&'a str>,
    /// The origin the response names as its issuer (RFC 9207), when known.
    pub issuer: Option<&'a str>,
    /// The scopes of the credential authorizing this grant. Recorded on the
    /// grant so the session redeemed from it inherits them, which is what
    /// keeps a session from ever being broader than what asked for it.
    pub scopes: &'a [String],
    /// Absolute deadline inherited from the authorizing credential, if any.
    pub credential_expires_at: Option<i64>,
    /// How the consenting credential began, recorded on the grant for the
    /// same reason: a session redeemed from it is never more interactive
    /// than the consent (RFC-031 decision 7).
    pub origin: crate::storage::database::SessionOrigin,
    /// The API token the consenting credential descends from, recorded on
    /// the grant so that revoking it ends the session redeemed from it.
    pub authorizing_token_id: Option<Uuid>,
}

/// The credential asking for an API token, and so what bounds the one it
/// mints: no scope it does not hold, no deadline past its own, and a lineage
/// that ends with its token's revocation.
#[derive(Debug, Clone, Copy)]
pub struct MintingCredential<'a> {
    pub scopes: &'a [String],
    pub expires_at: Option<i64>,
    pub authorizing_token_id: Option<Uuid>,
}

impl MintingCredential<'static> {
    /// The command line: a shell on the host, holding the whole account
    /// authority, not a credential that could have been narrowed.
    pub const OPERATOR: Self = Self {
        scopes: &[],
        expires_at: None,
        authorizing_token_id: None,
    };
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UserItem {
    pub id: Uuid,
    pub username: String,
    pub role: AccountRole,
    pub disabled: bool,
    pub has_subsonic_credential: bool,
    pub folder_ids: Vec<Uuid>,
    /// The identity at the configured provider this account is linked to, if
    /// any (RFC-031 decision 5). Always `None` without a provider.
    pub oidc: Option<OidcLink>,
    /// Whether this account was made for the provider: at its first sign-in,
    /// by a setup through the provider, or by an administrator without a
    /// password (RFC-031 decision 7). Its web password was then one nobody
    /// knows, so unlinking it may leave it no way in, unless an administrator
    /// has given it one since.
    pub created_by_provider: bool,
    /// Whether the provider sets this account's role, through
    /// `WAVEFLOW_OIDC_ADMIN_GROUP` (decision 6): a change by hand is refused.
    pub role_managed_by_provider: bool,
}

/// A link between an account and an identity at the provider.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OidcLink {
    /// The identity's `sub`, as this client receives it.
    pub subject: String,
    pub linked_at: i64,
    pub last_sign_in_at: Option<i64>,
}

pub struct UserUpdate<'a> {
    pub admin: Option<bool>,
    pub disabled: Option<bool>,
    pub folder_ids: Option<&'a [Uuid]>,
    pub subsonic_password: Option<&'a str>,
    pub web_password: Option<&'a str>,
}
