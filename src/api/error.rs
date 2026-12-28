//! The API error type and the mappings onto it.
//!
//! Split out of `http.rs`; `mod.rs` re-exports it, so `crate::api::*` paths are unchanged.

use super::*;

#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorResponse {
    pub code: &'static str,
    pub message: &'static str,
}

#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    Forbidden,
    Validation,
    /// The request is well formed but collides with existing state: an
    /// operation id replayed with a different payload, or a name already taken.
    /// Distinct from `Validation` so a client can tell "my request is malformed"
    /// from "my retry is inconsistent" — both permanent, different fixes.
    Conflict,
    /// The sync cursor precedes the oldest retained event. Same 409 status as
    /// `Conflict` but a distinct code, because the reactions are opposite:
    /// a conflict means mint a new operation id, this one means discard the
    /// local projection and take a fresh snapshot.
    CursorExpired,
    /// The caller's previous request of the same kind is still running.
    TooManyRequests,
    /// Too many failed sign-ins for this account from this address
    /// (RFC-017). Answered with `Retry-After`, and nothing was checked.
    SignInThrottled,
    /// First-run setup is open and the setup token is missing or wrong
    /// (RFC-019 decision 1). Its own code, so the setup screen can say which
    /// field to correct.
    SetupTokenRejected,
    /// A browser request whose `Origin` is well formed but is not the
    /// server's: not `WAVEFLOW_PUBLIC_URL` when it is set, not the `Host`
    /// otherwise. Its own code, so the sign-in screen can say that the address
    /// is wrong rather than the password: the usual cause is a public URL set
    /// while the server is opened at another address.
    OriginRejected,
    /// A web sign-out that named an account, sent with a cookie that is not
    /// that account's live session: another account signed in from another
    /// tab, or the session is over or was renewed since. Nothing was ended and
    /// the cookies are left alone; the page reads itself again to learn who
    /// is signed in.
    SessionChanged,
    /// A share asked for inside Home Assistant (RFC-030 decision 8) on a
    /// server with no `WAVEFLOW_PUBLIC_URL`: its link would have no address
    /// anyone outside the panel could open, so none is made.
    ShareAddressMissing,
    /// A Subsonic password asked for, read or set while the façade is turned
    /// off (`WAVEFLOW_SUBSONIC_ENABLED=false`, RFC-031 decision 8): it would
    /// open nothing.
    SubsonicDisabled,
    /// A role change on an account whose role the OpenID Connect provider
    /// sets, through `WAVEFLOW_OIDC_ADMIN_GROUP` (RFC-031 decision 6).
    RoleManagedByProvider,
    /// A library asked to accept uploads whose folder the server cannot
    /// write to (RFC-036 decision 1).
    LibraryNotWritable,
    /// A sign-in through the OpenID Connect provider was refused (RFC-031
    /// decision 11): one code of a fixed list, never what the provider wrote.
    Oidc(crate::auth::oidc::Refusal),
    /// The provider's sign-in asked for on Home Assistant's ingress, where its
    /// redirect cannot come back (RFC-031 decision 12).
    OidcUnavailableHere,
    /// A gesture that binds or unbinds an identity, asked on an API token, a
    /// delegated session or a `legacy` one: none proves a person signed in
    /// (RFC-031 decision 5).
    InteractiveSessionRequired,
    /// A password asked again of a signed-in person was wrong. Not `401`: the
    /// session is fine, and a `401` would send the client to refresh it.
    PasswordIncorrect,
    /// The provider-only mode (RFC-031 decision 7): no password signs anyone
    /// in, is set, or sets up the instance.
    PasswordSignInDisabled,
    /// The provider-only mode: what opens a new way in needs a session the
    /// provider opened, whatever else the caller holds.
    ProviderSignInRequired,
    /// The radio directory is off, or no host of it answered in time. Its own
    /// message, since the generic one speaks of authentication.
    DirectoryUnavailable,
    /// A directory station asked for with an address that is no longer the
    /// one the directory gives: nothing was added, and the client should
    /// show the station again before offering it.
    DirectoryStationChanged,
    /// The account has sent the radio directory as many questions as an hour
    /// allows; what this server already holds is still answered.
    DirectoryBudgetSpent,
    /// A queue write named the revision it replaces, and the queue has moved
    /// since (RFC-033 decision 8): nothing was written, and the client reads
    /// the queue again before deciding what to write.
    QueueRevisionMoved,
    /// A write of a worker's grant named the grant it replaces, and the
    /// grant has moved since (RFC-033 decision 3): nothing was written, and
    /// the client reads the worker again and makes its change on that.
    WorkerGrantMoved,
    /// The MusicBrainz enrichment asked for where a switch is off: the
    /// operator's, or the library's own (RFC-032 decision 2). Nothing is sent.
    EnrichmentOff,
    /// The album has no match the act applies to: nothing to accept, to refuse
    /// or to take back (RFC-032 decision 10).
    EnrichmentNotWaiting,
    /// The album, its match or its library changed while MusicBrainz was being
    /// asked. Nothing was written.
    EnrichmentMoved,
    /// The release is gone from MusicBrainz, or none of the album's tracks is
    /// on it any more. Nothing was written.
    EnrichmentUnfit,
    /// A job operation refused for a reason of its own (RFC-033 decisions 4
    /// and 5), each with its own code so a worker or a client can act on it.
    Job(JobRefusal),
    Unavailable,
    NotFound,
    /// The track a request names is not one the account can see: it never was,
    /// its file is gone, or it is in a library the account is not a member of,
    /// and the answer does not say which. Its own code, because the router
    /// answers `not_found` for a path no route handles: a client holding a
    /// listen to deliver may drop it on this one, and keeps it on that one.
    TrackNotFound,
}

/// Why a job operation was refused, as the wire says it.
#[derive(Debug, Clone, Copy)]
pub enum JobRefusal {
    /// `409 worker_attempt_ended`: the attempt is no longer the job's. Drop
    /// the job.
    AttemptEnded,
    /// `410 worker_job_stopped`: the job was cancelled, refused or failed
    /// past its limit while the attempt ran. Stop.
    JobStopped,
    /// `409 worker_hello_required`: say `hello` under this token first.
    HelloRequired,
    /// `409 job_kind_off`: the library does not let this kind be asked for.
    KindOff,
    /// `429 request_limit_reached`: as many live requests in the library as a
    /// member may have.
    RequestLimit,
    /// `422 edition_not_in_group`: MusicBrainz files the edition under
    /// another release group than the one the request named.
    EditionNotInGroup,
    /// `503 musicbrainz_unavailable`: MusicBrainz could not be asked.
    CatalogueUnavailable,
    /// `403 worker_delivery_not_granted`: the library does not grant this
    /// worker `library:deliver`.
    DeliveryNotGranted,
    /// `409 library_closed`: the library has stopped accepting uploads.
    LibraryClosed,
}

impl From<AuthError> for ApiError {
    fn from(value: AuthError) -> Self {
        match value {
            AuthError::InvalidCredentials | AuthError::InvalidRefreshToken => Self::Unauthorized,
            AuthError::InvalidDeviceName => Self::Validation,
            AuthError::Throttled => Self::SignInThrottled,
            AuthError::Unavailable => Self::Unavailable,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let retry_after = matches!(self, Self::SignInThrottled);
        let (status, code, message) = match self {
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Authentication failed",
            ),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden", "Request rejected"),
            Self::SetupTokenRejected => (
                StatusCode::FORBIDDEN,
                "setup_token_rejected",
                "The setup token is missing or wrong",
            ),
            Self::ShareAddressMissing => (
                StatusCode::CONFLICT,
                "share_address_missing",
                "A share link needs the server's external address, WAVEFLOW_PUBLIC_URL",
            ),
            Self::Oidc(refusal) => {
                use crate::auth::oidc::Refusal;
                let (status, message) = match refusal {
                    Refusal::Unavailable => (
                        StatusCode::SERVICE_UNAVAILABLE,
                        "The identity provider could not be reached",
                    ),
                    Refusal::Cancelled => (
                        StatusCode::FORBIDDEN,
                        "The sign-in was declined at the identity provider",
                    ),
                    Refusal::Failed => (StatusCode::BAD_REQUEST, "The sign-in did not succeed"),
                    Refusal::NotAllowed => (
                        StatusCode::FORBIDDEN,
                        "This identity is not in a group allowed on this server",
                    ),
                    Refusal::AccountUnavailable => (
                        StatusCode::FORBIDDEN,
                        "No account is linked to this identity, and none could be created",
                    ),
                    Refusal::LinkConflict => (
                        StatusCode::CONFLICT,
                        "The identity or the account is already linked",
                    ),
                    Refusal::SetupClosed => (
                        StatusCode::CONFLICT,
                        "This server was set up meanwhile; nothing was created",
                    ),
                };
                (status, refusal.code(), message)
            }
            Self::OidcUnavailableHere => (
                StatusCode::CONFLICT,
                "oidc_unavailable_here",
                "Signing in through the identity provider is done from the server's own address",
            ),
            Self::PasswordIncorrect => (
                StatusCode::FORBIDDEN,
                "password_incorrect",
                "The password is not this account's",
            ),
            Self::PasswordSignInDisabled => (
                StatusCode::FORBIDDEN,
                "password_sign_in_disabled",
                "Passwords are turned off on this server: sign in through the identity provider",
            ),
            Self::ProviderSignInRequired => (
                StatusCode::FORBIDDEN,
                "provider_sign_in_required",
                "Sign in through the identity provider first: this needs a session it opened",
            ),
            Self::InteractiveSessionRequired => (
                StatusCode::FORBIDDEN,
                "interactive_session_required",
                "Sign in again: this needs a session a person opened",
            ),
            Self::RoleManagedByProvider => (
                StatusCode::CONFLICT,
                "role_managed_by_provider",
                "This account's role follows a group at the identity provider",
            ),
            Self::LibraryNotWritable => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "library_not_writable",
                "The server cannot write in this library's folder",
            ),
            Self::SubsonicDisabled => (
                StatusCode::CONFLICT,
                "subsonic_disabled",
                "The Subsonic API is turned off on this server",
            ),
            Self::OriginRejected => (
                StatusCode::FORBIDDEN,
                "origin_rejected",
                "The request did not come from the server's address",
            ),
            Self::SessionChanged => (
                StatusCode::CONFLICT,
                "session_changed",
                "The browser's session is not the one this sign-out names",
            ),
            Self::Validation => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation_error",
                "The request is invalid",
            ),
            Self::Conflict => (
                StatusCode::CONFLICT,
                "conflict",
                "The request conflicts with existing state",
            ),
            Self::CursorExpired => (
                StatusCode::CONFLICT,
                "cursor_expired",
                "The cursor precedes the oldest retained event; take a fresh snapshot",
            ),
            Self::TooManyRequests => (
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_requests",
                "The previous request is still running",
            ),
            Self::EnrichmentOff => (
                StatusCode::CONFLICT,
                "enrichment_off",
                "The MusicBrainz enrichment is off for this server or this library",
            ),
            Self::EnrichmentNotWaiting => (
                StatusCode::CONFLICT,
                "enrichment_not_waiting",
                "This album has no match this applies to",
            ),
            Self::EnrichmentMoved => (
                StatusCode::CONFLICT,
                "enrichment_moved",
                "The album changed while MusicBrainz was being asked; read it again",
            ),
            Self::EnrichmentUnfit => (
                StatusCode::CONFLICT,
                "enrichment_unfit",
                "MusicBrainz no longer has this release, or none of the album's tracks is on it",
            ),
            Self::DirectoryUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "radio_directory_unavailable",
                "The radio directory is off, or did not answer",
            ),
            Self::DirectoryStationChanged => (
                StatusCode::PRECONDITION_FAILED,
                "radio_directory_station_changed",
                "The station changed in the directory; find it again",
            ),
            Self::QueueRevisionMoved => (
                StatusCode::PRECONDITION_FAILED,
                "queue_revision_moved",
                "The queue changed since the revision this write names; read it again",
            ),
            Self::WorkerGrantMoved => (
                StatusCode::PRECONDITION_FAILED,
                "worker_grant_moved",
                "The grant changed since the one this write names; read it again",
            ),
            Self::DirectoryBudgetSpent => (
                StatusCode::TOO_MANY_REQUESTS,
                "radio_directory_budget_spent",
                "Too many directory searches this hour; try again later",
            ),
            Self::Unavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "service_unavailable",
                "Authentication is temporarily unavailable",
            ),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found", "Resource not found"),
            Self::TrackNotFound => (
                StatusCode::NOT_FOUND,
                "track_not_found",
                "No such track for this account",
            ),
            Self::Job(refusal) => match refusal {
                JobRefusal::AttemptEnded => (
                    StatusCode::CONFLICT,
                    "worker_attempt_ended",
                    "This attempt no longer holds the job",
                ),
                JobRefusal::JobStopped => (
                    StatusCode::GONE,
                    "worker_job_stopped",
                    "The job was stopped while this attempt ran",
                ),
                JobRefusal::HelloRequired => (
                    StatusCode::CONFLICT,
                    "worker_hello_required",
                    "Say hello under this token first",
                ),
                JobRefusal::KindOff => (
                    StatusCode::CONFLICT,
                    "job_kind_off",
                    "This library does not take this kind of request",
                ),
                JobRefusal::RequestLimit => (
                    StatusCode::TOO_MANY_REQUESTS,
                    "request_limit_reached",
                    "Too many requests waiting in this library",
                ),
                JobRefusal::EditionNotInGroup => (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "edition_not_in_group",
                    "This edition belongs to another release group",
                ),
                JobRefusal::CatalogueUnavailable => (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "musicbrainz_unavailable",
                    "MusicBrainz cannot be reached; try again later",
                ),
                JobRefusal::DeliveryNotGranted => (
                    StatusCode::FORBIDDEN,
                    "worker_delivery_not_granted",
                    "This library does not take deliveries from this worker",
                ),
                JobRefusal::LibraryClosed => (
                    StatusCode::CONFLICT,
                    "library_closed",
                    "This library does not accept uploads",
                ),
            },
            Self::SignInThrottled => (
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_attempts",
                "Too many failed sign-in attempts; try again later",
            ),
        };
        let mut response = (status, Json(ErrorResponse { code, message })).into_response();
        if retry_after {
            // The window the limiter counts over: by then, every failure that
            // filled it has aged out.
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
        }
        response
    }
}

pub(super) fn job_error(error: crate::services::JobError) -> ApiError {
    use crate::services::JobError;
    match error {
        JobError::Service(error) => service_error(error),
        JobError::AttemptEnded => ApiError::Job(JobRefusal::AttemptEnded),
        JobError::JobStopped => ApiError::Job(JobRefusal::JobStopped),
        JobError::HelloRequired => ApiError::Job(JobRefusal::HelloRequired),
        JobError::KindOff => ApiError::Job(JobRefusal::KindOff),
        JobError::RequestLimit => ApiError::Job(JobRefusal::RequestLimit),
        JobError::EditionNotInGroup => ApiError::Job(JobRefusal::EditionNotInGroup),
        JobError::CatalogueUnavailable => ApiError::Job(JobRefusal::CatalogueUnavailable),
        JobError::DeliveryNotGranted => ApiError::Job(JobRefusal::DeliveryNotGranted),
        JobError::LibraryClosed => ApiError::Job(JobRefusal::LibraryClosed),
    }
}

pub(super) fn db_error(error: sqlx::Error) -> ApiError {
    tracing::error!(error = %error, "catalog database operation failed");
    ApiError::Unavailable
}

pub(super) fn sync_error(error: crate::storage::sync::SyncError) -> ApiError {
    match error {
        crate::storage::sync::SyncError::Invalid => ApiError::Validation,
        crate::storage::sync::SyncError::Conflict => ApiError::Conflict,
        crate::storage::sync::SyncError::CursorExpired => ApiError::CursorExpired,
        crate::storage::sync::SyncError::Database(error) => db_error(error),
    }
}

/// [`service_error`] for a request whose only resource is one track, so that a
/// missing resource can be nothing else. `Forbidden` is named with `NotFound`:
/// a code of its own here would say that the track exists.
pub(super) fn track_error(error: crate::services::ServiceError) -> ApiError {
    use crate::services::ServiceError;
    match error {
        ServiceError::NotFound | ServiceError::Forbidden => ApiError::TrackNotFound,
        other => service_error(other),
    }
}

/// Maps a domain failure onto the HTTP surface. `Forbidden` deliberately answers
/// 404 like `NotFound`: telling a caller that a resource exists but belongs to
/// someone else would leak another tenant's catalogue, which is the same
/// no-existence-leak rule the Subsonic facade applies.
pub(super) fn service_error(error: crate::services::ServiceError) -> ApiError {
    use crate::services::ServiceError;
    match error {
        ServiceError::NotFound | ServiceError::Forbidden => ApiError::NotFound,
        ServiceError::CredentialGone => ApiError::Unauthorized,
        ServiceError::Invalid => ApiError::Validation,
        ServiceError::Conflict => ApiError::Conflict,
        ServiceError::Busy => ApiError::TooManyRequests,
        ServiceError::RoleManagedByProvider => ApiError::RoleManagedByProvider,
        ServiceError::QueueRevisionMoved => ApiError::QueueRevisionMoved,
        ServiceError::WorkerGrantMoved => ApiError::WorkerGrantMoved,
        ServiceError::LibraryNotWritable => ApiError::LibraryNotWritable,
        ServiceError::Unavailable => ApiError::Unavailable,
        ServiceError::Database(error) => db_error(error),
        ServiceError::Security(error) => {
            tracing::error!(error = %error, "catalog security operation failed");
            ApiError::Unavailable
        }
    }
}
