//! External workers (RFC-033): the registry an administrator keeps, and the
//! routes a worker calls.
//!
//! The two halves authenticate differently on purpose. The administrator's
//! routes take an account's credential, like every other administrative
//! route. The worker's take a worker token and nothing else, and no worker
//! token opens anything but them (RFC-033 decision 2).

use axum::Extension;

use super::*;
use crate::config::WorkerSettings;
use crate::storage::database::{WorkerIdentity, WorkerRecord};

/// The registry as the administration screen reads it.
#[derive(Debug, Serialize, ToSchema)]
pub struct WorkerRegistry {
    /// `WAVEFLOW_WORKERS`. Off, the routes a worker calls are not mounted and
    /// no worker can say `hello`; the registry is still kept, so a worker can
    /// be registered before the contract is turned on.
    pub enabled: bool,
    /// The protocol versions this server speaks.
    pub protocols: Vec<String>,
    /// The capabilities it recognises.
    pub capabilities: Vec<String>,
    pub workers: Vec<WorkerRecord>,
}

/// A worker to register.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterWorkerRequest {
    /// Up to sixty-four characters, unique on the server whatever their case.
    pub name: String,
    /// What it is for, up to five hundred characters.
    #[serde(default)]
    pub description: String,
    /// How many jobs it may hold at once, from one to sixty-four; four when
    /// absent.
    #[serde(default)]
    pub max_jobs: Option<i64>,
}

/// A change to a worker; a field left out is left as it is.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdateWorkerRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub max_jobs: Option<i64>,
    /// `true` stops the worker's token at once; `false` lets it in again.
    #[serde(default)]
    pub disabled: Option<bool>,
}

/// A worker with its token. The token appears here and nowhere else, ever
/// again.
#[derive(Debug, Serialize, ToSchema)]
pub struct WorkerWithSecret {
    #[serde(flatten)]
    pub worker: WorkerRecord,
    /// Shown once. Only its SHA-256 hash is stored, so it cannot be recovered;
    /// a worker that loses it is given another.
    pub secret: String,
}

/// The software a worker runs.
#[derive(Debug, Deserialize, ToSchema)]
pub struct WorkerSoftware {
    pub name: String,
    pub version: String,
}

/// A worker's first call (RFC-033 decision 9).
#[derive(Debug, Deserialize, ToSchema)]
pub struct WorkerHelloRequest {
    /// The protocol versions it speaks, the one it prefers first.
    pub protocols: Vec<String>,
    pub software: WorkerSoftware,
    /// The capabilities it implements.
    #[serde(default)]
    pub capabilities: Vec<String>,
}

#[utoipa::path(get, path = "/api/v2/admin/workers", tag = "workers", responses((status = 200, body = WorkerRegistry), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse)))]
pub async fn list_workers(
    State(state): State<AppState>,
    Extension(settings): Extension<WorkerSettings>,
    headers: HeaderMap,
) -> Result<Json<WorkerRegistry>, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    let workers = state
        .services
        .workers(actor.id)
        .await
        .map_err(service_error)?;
    Ok(Json(WorkerRegistry {
        enabled: settings.enabled,
        protocols: owned(crate::services::WORKER_PROTOCOLS),
        capabilities: owned(crate::services::WORKER_CAPABILITIES),
        workers,
    }))
}

/// Registers a worker and hands back its token, once.
///
/// A credential minted, so it asks what minting an API token asks — in the
/// provider-only mode, a session the provider opened (RFC-031 decision 7) —
/// and more: a session a person opened, never an API token or a session one
/// authorized (see [`require_person`]).
#[utoipa::path(post, path = "/api/v2/admin/workers", tag = "workers", request_body = RegisterWorkerRequest, responses((status = 201, body = WorkerWithSecret), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "Not an administrator; `interactive_session_required` on an API token, or on a session an API token authorized; or `provider_sign_in_required` in the provider-only mode (RFC-031 decision 7), to any caller but a session the provider opened"), (status = 409, body = ErrorResponse, description = "Another worker already has that name"), (status = 422, body = ErrorResponse)))]
pub async fn register_worker(
    State(state): State<AppState>,
    Caller { user: actor, .. }: Caller<Administers>,
    Json(request): Json<RegisterWorkerRequest>,
) -> Result<(StatusCode, Json<WorkerWithSecret>), ApiError> {
    require_provider_session(&state, &actor)?;
    require_person(&actor)?;
    let (worker, secret) = state
        .services
        .register_worker(
            worker_actor(&actor),
            &request.name,
            &request.description,
            request.max_jobs,
        )
        .await
        .map_err(registry_error)?;
    Ok((
        StatusCode::CREATED,
        Json(WorkerWithSecret { worker, secret }),
    ))
}

#[utoipa::path(patch, path = "/api/v2/admin/workers/{worker_id}", tag = "workers", params(("worker_id" = Uuid, Path)), request_body = UpdateWorkerRequest, responses((status = 200, body = WorkerRecord), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "Not an administrator; or, to put a disabled worker back in service with `disabled: false`, what registering asks: `interactive_session_required` on an API token or a session one authorized, `provider_sign_in_required` in the provider-only mode"), (status = 404, body = ErrorResponse), (status = 409, body = ErrorResponse, description = "Another worker already has that name"), (status = 422, body = ErrorResponse)))]
pub async fn update_worker(
    State(state): State<AppState>,
    Caller { user: actor, .. }: Caller<Administers>,
    Path(worker_id): Path<Uuid>,
    Json(request): Json<UpdateWorkerRequest>,
) -> Result<Json<WorkerRecord>, ApiError> {
    // Enabling a worker puts its token back in service: the same act as
    // handing one out, so it asks what registering asks. Disabling, renaming
    // and deleting hand nothing out.
    if request.disabled == Some(false) {
        require_provider_session(&state, &actor)?;
        require_person(&actor)?;
    }
    state
        .services
        .update_worker(
            worker_actor(&actor),
            worker_id,
            crate::services::WorkerUpdate {
                name: request.name,
                description: request.description,
                max_jobs: request.max_jobs,
                disabled: request.disabled,
            },
        )
        .await
        .map(Json)
        .map_err(registry_error)
}

/// Gives a worker a new token, once; the old one stops working at once.
#[utoipa::path(post, path = "/api/v2/admin/workers/{worker_id}/token", tag = "workers", params(("worker_id" = Uuid, Path)), responses((status = 200, body = WorkerWithSecret), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse, description = "Not an administrator; `interactive_session_required` on an API token, or on a session an API token authorized; or `provider_sign_in_required` in the provider-only mode (RFC-031 decision 7)"), (status = 404, body = ErrorResponse)))]
pub async fn rotate_worker_token(
    State(state): State<AppState>,
    Path(worker_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Json<WorkerWithSecret>, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    require_provider_session(&state, &actor)?;
    require_person(&actor)?;
    let (worker, secret) = state
        .services
        .rotate_worker_token(worker_actor(&actor), worker_id)
        .await
        .map_err(registry_error)?;
    Ok(Json(WorkerWithSecret { worker, secret }))
}

#[utoipa::path(delete, path = "/api/v2/admin/workers/{worker_id}", tag = "workers", params(("worker_id" = Uuid, Path)), responses((status = 204), (status = 401, body = ErrorResponse), (status = 403, body = ErrorResponse), (status = 404, body = ErrorResponse)))]
pub async fn delete_worker(
    State(state): State<AppState>,
    Path(worker_id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let actor = authenticated(&state, &headers, Access::Admin).await?;
    state
        .services
        .delete_worker(worker_actor(&actor), worker_id)
        .await
        .map_err(registry_error)?;
    Ok(StatusCode::NO_CONTENT)
}

/// A worker's first call: the protocol versions it speaks, its software and
/// the capabilities it implements (RFC-033 decision 9).
///
/// Only a worker token opens it, and only while `WAVEFLOW_WORKERS` is on.
#[utoipa::path(post, path = "/api/v2/worker/hello", tag = "workers", request_body = WorkerHelloRequest, responses((status = 200, body = crate::services::WorkerHelloAnswer), (status = 401, body = ErrorResponse, description = "Not a worker token, or one whose worker is disabled, deleted or given a new token since"), (status = 404, body = ErrorResponse, description = "`WAVEFLOW_WORKERS` is off"), (status = 422, body = ErrorResponse)))]
pub async fn worker_hello(
    State(state): State<AppState>,
    WorkerCaller(worker): WorkerCaller,
    Json(request): Json<WorkerHelloRequest>,
) -> Result<Json<crate::services::WorkerHelloAnswer>, ApiError> {
    state
        .services
        .worker_hello(
            &worker,
            crate::services::WorkerHello {
                protocols: request.protocols,
                software_name: request.software.name,
                software_version: request.software.version,
                capabilities: request.capabilities,
            },
        )
        .await
        .map(Json)
        .map_err(|error| match error {
            // Disabled, deleted or given a new token between the token's check
            // and the write: answered as the token now would be.
            crate::services::ServiceError::NotFound => ApiError::Unauthorized,
            other => service_error(other),
        })
}

/// The worker a request's bearer belongs to.
///
/// A token that is not a worker token is refused by its shape, before any
/// lookup; one that is, but names no enabled worker, is refused the same way.
pub(super) async fn authenticated_worker(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<WorkerIdentity, ApiError> {
    let token = bearer_token(headers).ok_or(ApiError::Unauthorized)?;
    state
        .services
        .authenticate_worker(token)
        .await
        .map_err(service_error)?
        .ok_or(ApiError::Unauthorized)
}

/// The worker calling a route that takes a body, resolved before the body is
/// read: [`authenticated_worker`] as an extractor of the request's head, for
/// the reason [`Caller`] gives. A worker's identity is its own (RFC-033), a
/// `wfw_` token that opens nothing an account's does, so it has its own
/// extractor rather than a level of [`Caller`]. What the worker may do in a
/// library, grant by grant, is still checked by the services on every call.
#[derive(Debug)]
pub struct WorkerCaller(pub WorkerIdentity);

impl axum::extract::FromRequestParts<AppState> for WorkerCaller {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        authenticated_worker(state, &parts.headers).await.map(Self)
    }
}

/// Refuses to mint a worker token on a credential no person opened.
///
/// What an API token mints inherits its deadline and dies with its
/// revocation; a worker token would inherit neither, so a token revoked
/// because it leaked would leave the worker it registered still working, and
/// one revoked while its request waited for the writer gate could still
/// register one. Rather than carry that lineage into the registry, the
/// registry is kept to a session a person opened, with a password or through
/// the provider: not an API token, not a session an API token authorized, not
/// a `legacy` one that may have been either.
fn require_person(actor: &crate::auth::authentication::AuthUser) -> Result<(), ApiError> {
    if actor.credential.is_interactive()
        && actor.authorizing_token_id.is_none()
        && actor.credential_expires_at.is_none()
    {
        Ok(())
    } else {
        Err(ApiError::InteractiveSessionRequired)
    }
}

/// The actor as the registry checks it again inside its write.
fn worker_actor(actor: &crate::auth::authentication::AuthUser) -> crate::services::WorkerActor {
    crate::services::WorkerActor {
        id: actor.id,
        session_id: actor.session_id,
    }
}

/// A registry write's failure on the wire. The route already required an
/// administrator, so `Forbidden` here means the account lost that role while
/// the request waited for the writer gate: `403`, as the same change made
/// before the request would have answered, and not the `404` other surfaces
/// blur it into. A session signed out meanwhile is `CredentialGone`, a `401`.
fn registry_error(error: crate::services::ServiceError) -> ApiError {
    match error {
        crate::services::ServiceError::Forbidden => ApiError::Forbidden,
        other => service_error(other),
    }
}

fn owned(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

/// The registry's routes, and the worker's when the contract is on.
///
/// The administrator's are always mounted: keeping the registry is
/// preparation, and lets nothing in. The worker's are mounted only when
/// `WAVEFLOW_WORKERS` is on, so off they answer the JSON `404` of an unknown
/// path, as RFC-033 decision 10 says, without a check a new route could
/// forget.
pub fn workers_router(state: AppState, settings: WorkerSettings) -> Router {
    let mut router = Router::new()
        .route(
            "/api/v2/admin/workers",
            get(list_workers).post(register_worker),
        )
        .route(
            "/api/v2/admin/workers/{worker_id}",
            axum::routing::patch(update_worker).delete(delete_worker),
        )
        .route(
            "/api/v2/admin/workers/{worker_id}/token",
            post(rotate_worker_token),
        );
    if settings.enabled {
        router = router.route("/api/v2/worker/hello", post(worker_hello));
    }
    let router = super::worker_jobs::job_routes(
        router,
        settings.enabled,
        state.upload_batch_body_limit,
        state.upload_chunk_body_limit,
    );
    router.layer(Extension(settings)).with_state(state)
}
