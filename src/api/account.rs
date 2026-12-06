//! The signed-in account, as the credential itself sees it.
//!
//! A client that holds a bearer learns which account it belongs to and whether
//! that credential may act as an administrator. The acquisition sidecar uses
//! this to name a request's owner and decide who may approve: the browser
//! never tells it who the caller is.

use super::*;

#[derive(Debug, Serialize, ToSchema)]
pub struct OwnAccount {
    pub id: Uuid,
    pub username: String,
    pub role: crate::storage::database::AccountRole,
    /// Administrative authority of **this credential**: the account's role and
    /// the scopes the credential arrived with, together. A narrowed API token
    /// of an administrator answers `false`, as the administrative routes do.
    pub admin: bool,
}

#[utoipa::path(
    get,
    path = "/api/v2/account",
    tag = "account",
    responses(
        (status = 200, body = OwnAccount),
        (status = 401, body = ErrorResponse)
    )
)]
pub async fn own_account(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<OwnAccount>, ApiError> {
    let user = authenticated(&state, &headers, Access::Read).await?;
    let admin = user.role == crate::storage::database::AccountRole::Admin
        && Access::Admin.granted_by(&user.scopes);
    Ok(Json(OwnAccount {
        id: user.id,
        username: user.username,
        role: user.role,
        admin,
    }))
}
