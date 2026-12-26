//! Who is calling, and what their token is allowed to do.
//!
//! Split out of `http.rs`; `mod.rs` re-exports it, so `crate::api::*` paths are unchanged.

use super::*;

/// What a route needs of the credential it was called with.
///
/// Chosen at every call of [`authenticated`], which is the only way into a
/// route, so a new route cannot be written without deciding: the compiler asks
/// the question. That is the whole reason this is a parameter rather than a
/// second helper a handler may forget to call — which is exactly what happened
/// to the scope list, stored since the foundations and read by nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// Reads the caller's own catalogue and user data.
    Read,
    /// Writes on the caller's behalf: playlists, favorites, ratings, the
    /// queue, bookmarks, shares, scrobbles and scans.
    Write,
    /// Acts on the instance: accounts, libraries, memberships, credentials.
    Admin,
}

/// The scope that admits the administrative routes.
pub(super) const ADMIN_SCOPE: &str = "admin";

/// The scope that admits any mutation.
pub(super) const WRITE_SCOPE: &str = "write";

impl Access {
    /// Every level, so a caller can ask about all of them without writing the
    /// list again. [`DomainServices::create_own_api_token`] does: bounding
    /// what a credential may hand on means comparing authority, and authority
    /// is these three.
    pub(crate) const ALL: [Self; 3] = [Self::Read, Self::Write, Self::Admin];

    /// Refuses a caller already resolved whose account or credential may not
    /// do this: the second half of [`authenticated`], for the route that
    /// learns only from its body how much it is asked for.
    pub(crate) fn require(
        self,
        user: &crate::auth::authentication::AuthUser,
    ) -> Result<(), ApiError> {
        let role_ok =
            self != Self::Admin || user.role == crate::storage::database::AccountRole::Admin;
        if role_ok && self.granted_by(&user.scopes) {
            Ok(())
        } else {
            Err(ApiError::Forbidden)
        }
    }

    /// Whether a credential carrying `scopes` may do this.
    ///
    /// An empty list is unrestricted: a session, an OAuth grant and a token
    /// issued without scopes all carry the account's full authority, so nothing
    /// that works today stops working.
    ///
    /// A non-empty list grants only what it names, and a name this server does
    /// not know grants nothing — so `catalog:read` reads and does no more,
    /// without needing a vocabulary of every possible scope. `admin` implies
    /// `write`: a credential trusted to create accounts is not usefully barred
    /// from creating a playlist, and the surprise would be the other way round.
    pub(crate) fn granted_by(self, scopes: &[String]) -> bool {
        if scopes.is_empty() {
            return true;
        }
        let holds = |wanted: &str| scopes.iter().any(|scope| scope == wanted);
        match self {
            Self::Read => true,
            Self::Write => holds(WRITE_SCOPE) || holds(ADMIN_SCOPE),
            Self::Admin => holds(ADMIN_SCOPE),
        }
    }
}

/// Resolves the caller and checks, in one place, that the credential may do
/// what the route is about to do.
///
/// Both halves of administrative authority live here: an active administrator,
/// on a credential that has not been narrowed away from it. A token cannot
/// promote an ordinary account, and an administrator's token is not widened by
/// whose account it belongs to.
///
/// It could widen itself, once: minting a session through the authorization
/// code flow returned one carrying the account's whole authority, whatever the
/// credential that asked. That is closed where it belongs now — the grant
/// records the caller's scopes and the session inherits them — rather than by
/// a rule this function has to know about.
pub(crate) async fn authenticated(
    state: &AppState,
    headers: &HeaderMap,
    access: Access,
) -> Result<crate::auth::authentication::AuthUser, ApiError> {
    let token = bearer_token(headers).ok_or(ApiError::Unauthorized)?;
    let user = state
        .auth
        .authenticate(token)
        .await
        .map_err(ApiError::from)?;
    access.require(&user)?;
    Ok(user)
}

/// What a route needs of its caller, as a type: the parameter of [`Caller`].
pub trait Level: Send + Sync + 'static {
    const ACCESS: Access;
}

/// [`Access::Read`], named in a signature.
#[derive(Debug)]
pub struct Reads;

/// [`Access::Write`], named in a signature.
#[derive(Debug)]
pub struct Writes;

/// [`Access::Admin`], named in a signature.
#[derive(Debug)]
pub struct Administers;

impl Level for Reads {
    const ACCESS: Access = Access::Read;
}

impl Level for Writes {
    const ACCESS: Access = Access::Write;
}

impl Level for Administers {
    const ACCESS: Access = Access::Admin;
}

/// The caller of a route that takes a body, resolved before the body is read.
///
/// axum runs a handler's extractors in the order its signature names them,
/// and the one that reads the body comes last. A handler that took
/// `Json<T>` and called [`authenticated`] in its first line had the body
/// read, and parsed, for a caller it had not looked at yet: anyone reached
/// the JSON parser, and the routes with a raised limit held megabytes for a
/// stranger, on the way to a 401. This is [`authenticated`] as an extractor of
/// the request's head, so naming it ahead of the body puts the check ahead of
/// the read, and the level is still chosen route by route, in the signature
/// where it cannot be left out: `Caller { user, .. }: Caller<Writes>`.
///
/// It decides who is calling and what the credential may do, and nothing
/// about the resource: whether this account may touch this playlist or this
/// library is still the services' question, asked in their queries.
///
/// A route with no body may go on calling [`authenticated`]; one that takes
/// a body must not, and `scripts/check-auth-before-body.sh` holds that in CI.
#[derive(Debug)]
pub struct Caller<L> {
    pub user: crate::auth::authentication::AuthUser,
    level: std::marker::PhantomData<L>,
}

impl<L: Level> axum::extract::FromRequestParts<AppState> for Caller<L> {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = authenticated(state, &parts.headers, L::ACCESS).await?;
        Ok(Self {
            user,
            level: std::marker::PhantomData,
        })
    }
}

/// The caller of a library operation as the services weigh it (RFC-021): its
/// account, and whether the credential it came in on carries administrative
/// authority — the same two halves [`authenticated`] checks for
/// [`Access::Admin`]. A route that admits a narrower credential must not let
/// the account's role stand in for what the credential lacks.
pub(crate) fn library_actor(
    user: &crate::auth::authentication::AuthUser,
) -> crate::services::LibraryActor {
    crate::services::LibraryActor {
        id: user.id,
        admin_credential: user.role == crate::storage::database::AccountRole::Admin
            && Access::Admin.granted_by(&user.scopes),
        as_server: true,
    }
}

/// The bearer token, whatever case the client spelled the scheme in.
///
/// RFC 7235 §2.1 makes the scheme name case-insensitive, so `bearer` is as
/// valid as `Bearer`. Matching the spelling exactly turned a conforming client
/// away as unauthenticated.
pub(super) fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    let (scheme, token) = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("Bearer")
        .then_some(token)
        .filter(|token| !token.is_empty())
}

pub(super) async fn mutation_context(
    state: &AppState,
    headers: &HeaderMap,
    user_id: Uuid,
) -> Result<crate::storage::sync::MutationContext, ApiError> {
    let operation_id =
        optional_uuid_header(headers, OPERATION_ID_HEADER)?.unwrap_or_else(Uuid::new_v4);
    let origin_device_id = origin_device(state, headers, user_id).await?;
    Ok(crate::storage::sync::MutationContext {
        operation_id,
        origin_device_id,
    })
}

/// The device a caller says it is, once the server has agreed it is theirs.
///
/// Split out of [`mutation_context`] because library changes need the device
/// and have no use for an operation id: nothing about a scan or a correction is
/// replayed, so minting one would be inventing a fact. The ownership check is
/// the part that matters and it is shared — an unchecked header would let one
/// account attribute its writes to another account's device, and every client
/// filtering its own changes out of the feed would then drop somebody else's.
pub(crate) async fn origin_device(
    state: &AppState,
    headers: &HeaderMap,
    user_id: Uuid,
) -> Result<Option<Uuid>, ApiError> {
    let origin_device_id = optional_uuid_header(headers, DEVICE_ID_HEADER)?;
    if let Some(device_id) = origin_device_id {
        let owned = state
            .sync
            .device_belongs_to_user(user_id, device_id)
            .await
            .map_err(db_error)?;
        if !owned {
            return Err(ApiError::Validation);
        }
    }
    Ok(origin_device_id)
}

pub(super) fn optional_uuid_header(
    headers: &HeaderMap,
    name: &'static str,
) -> Result<Option<Uuid>, ApiError> {
    headers
        .get(name)
        .map(|value| {
            value
                .to_str()
                .ok()
                .and_then(|value| Uuid::parse_str(value).ok())
                .ok_or(ApiError::Validation)
        })
        .transpose()
}

/// Whether the provider-only mode is on (RFC-031 decision 7).
pub(crate) fn provider_only(state: &AppState) -> bool {
    state.provider_only()
}

/// In the provider-only mode, what opens a new way in needs a session the
/// provider opened (decision 7's table): never a password session, a
/// delegated or `legacy` one, nor an API token whatever its scopes.
/// Alongside, it asks nothing more than the route already did.
pub(crate) fn require_provider_session(
    state: &AppState,
    user: &crate::auth::authentication::AuthUser,
) -> Result<(), ApiError> {
    use crate::storage::database::{CredentialKind, SessionOrigin};
    if provider_only(state) && user.credential != CredentialKind::Session(SessionOrigin::Oidc) {
        return Err(ApiError::ProviderSignInRequired);
    }
    Ok(())
}
