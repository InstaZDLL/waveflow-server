//! User administration and Subsonic credentials.
//!
//! Split out of `http.rs`; `mod.rs` re-exports it, so `crate::api::*` paths are unchanged.

use super::*;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateUserRequest {
    pub username: String,
    /// The web password. Required unless `oidc_subject` names the account's
    /// identity at the provider; refused in the provider-only mode
    /// (`password_sign_in_disabled`), where an account is created without
    /// one (RFC-031 decision 7).
    #[serde(default)]
    pub web_password: Option<String>,
    /// The `sub` the provider gives this person, to link the account at its
    /// creation. Without it, in the provider-only mode, the account is
    /// linked afterwards by an invitation.
    #[serde(default)]
    pub oidc_subject: Option<String>,
    pub role: crate::storage::database::AccountRole,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateUserRequest {
    pub role: Option<crate::storage::database::AccountRole>,
    pub disabled: Option<bool>,
    pub library_ids: Option<Vec<Uuid>>,
    pub subsonic_password: Option<String>,
    pub web_password: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct SetSubsonicCredentialRequest {
    pub password: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SubsonicCredentialResponse {
    /// Shown once. Only its SHA-256 hash is stored by the server.
    pub api_key: String,
}

#[utoipa::path(get, path = "/api/v2/admin/users", tag = "administration", responses((status = 200, body = [crate::services::UserItem]), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse)))]
pub async fn list_users(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::services::UserItem>>, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    state
        .services
        .users(actor.id)
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(post, path = "/api/v2/admin/users", tag = "administration", request_body = CreateUserRequest, responses((status = 201, body = crate::services::UserItem), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "Not an administrator; or, in the provider-only mode, `password_sign_in_disabled` for a `web_password` and `provider_sign_in_required` to any caller but a session the provider opened"), (status = 409, body = ErrorResponse, description = "The username is taken, or the `oidc_subject` is another account's"), (status = 422, body = ErrorResponse)))]
pub async fn create_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<crate::services::UserItem>), ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    require_provider_session(&state, &actor)?;
    let only = provider_only(&state);
    let user = match (
        request.web_password.as_deref(),
        request.oidc_subject.as_deref(),
    ) {
        (Some(_), _) if only => return Err(ApiError::PasswordSignInDisabled),
        (Some(password), None) => {
            state
                .services
                .create_web_user(actor.id, &request.username, password, request.role)
                .await
        }
        // One way in or the other: an account with both would leave which one
        // it is meant to use unsaid.
        (Some(_), Some(_)) => return Err(ApiError::Validation),
        // No password: the provider is the way in. Alongside, the `sub` is
        // then required, or nobody could sign in to the account at all.
        (None, subject) if only || subject.is_some() => {
            state
                .services
                .create_provider_user(actor.id, &request.username, request.role, subject)
                .await
        }
        (None, _) => return Err(ApiError::Validation),
    }
    .map_err(service_error)?;
    Ok((StatusCode::CREATED, Json(user)))
}

#[utoipa::path(patch, path = "/api/v2/admin/users/{username}", tag = "administration", params(("username" = String, Path)), request_body = UpdateUserRequest, responses((status = 200, body = crate::services::UserItem), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "Not an administrator; or, in the provider-only mode, `password_sign_in_disabled` for a `web_password` and `provider_sign_in_required` for a `subsonic_password` from any caller but a session the provider opened"), (status = 404, body = ErrorResponse), (status = 422, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "`subsonic_disabled`: `subsonic_password` was given while the Subsonic API is turned off on this server (`WAVEFLOW_SUBSONIC_ENABLED=false`)")))]
pub async fn update_user(
    State(state): State<AppState>,
    Path(username): Path<String>,
    headers: HeaderMap,
    Json(request): Json<UpdateUserRequest>,
) -> Result<Json<crate::services::UserItem>, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    if request.web_password.is_some() && provider_only(&state) {
        return Err(ApiError::PasswordSignInDisabled);
    }
    if request.subsonic_password.is_some() {
        require_subsonic(&state)?;
        require_provider_session(&state, &actor)?;
    }
    state
        .services
        .update_user(
            actor.id,
            &username,
            crate::services::UserUpdate {
                admin: request
                    .role
                    .map(|role| role == crate::storage::database::AccountRole::Admin),
                disabled: request.disabled,
                folder_ids: request.library_ids.as_deref(),
                subsonic_password: request.subsonic_password.as_deref(),
                web_password: request.web_password.as_deref(),
            },
        )
        .await
        .map(Json)
        .map_err(service_error)
}

#[utoipa::path(delete, path = "/api/v2/admin/users/{username}", tag = "administration", params(("username" = String, Path)), responses((status = 204, description = "Deleted, with everything the account owned, and recorded as `account.deleted`"), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, body = ErrorResponse, description = "No such account, or the caller's own"), (status = 409, body = ErrorResponse, description = "`conflict`: the account owns a library, which would go with it; disable it instead")))]
pub async fn delete_user(
    State(state): State<AppState>,
    Path(username): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    state
        .services
        .delete_user(actor.id, &username)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(put, path = "/api/v2/admin/users/{username}/subsonic-credential", tag = "administration", params(("username" = String, Path)), request_body = SetSubsonicCredentialRequest, responses((status = 200, body = SubsonicCredentialResponse), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "Not an administrator; or `provider_sign_in_required` in the provider-only mode (RFC-031 decision 7), to any caller but a session the provider opened"), (status = 404, body = ErrorResponse), (status = 422, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "`subsonic_disabled`: the Subsonic API is turned off on this server (`WAVEFLOW_SUBSONIC_ENABLED=false`), so no Subsonic password is read or set")))]
pub async fn set_subsonic_credential(
    State(state): State<AppState>,
    Path(username): Path<String>,
    headers: HeaderMap,
    Json(request): Json<SetSubsonicCredentialRequest>,
) -> Result<Json<SubsonicCredentialResponse>, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    require_subsonic(&state)?;
    require_provider_session(&state, &actor)?;
    let api_key = state
        .services
        .set_subsonic_credential(actor.id, &username, &request.password)
        .await
        .map_err(service_error)?;
    Ok(Json(SubsonicCredentialResponse { api_key }))
}

#[utoipa::path(delete, path = "/api/v2/admin/users/{username}/subsonic-credential", tag = "administration", params(("username" = String, Path)), responses((status = 204), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "`subsonic_disabled`: the Subsonic API is turned off on this server (`WAVEFLOW_SUBSONIC_ENABLED=false`), so no Subsonic password is read or set")))]
pub async fn revoke_subsonic_credential(
    State(state): State<AppState>,
    Path(username): Path<String>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    require_subsonic(&state)?;
    state
        .services
        .revoke_subsonic_credential(actor.id, &username)
        .await
        .map_err(service_error)?;
    Ok(StatusCode::NO_CONTENT)
}
