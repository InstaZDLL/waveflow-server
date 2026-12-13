//! The routes and schemas of the external workers (RFC-033), kept apart from
//! the rest of the document only for size. They are merged in before the
//! passes that state what holds of every route, so those passes treat them as
//! any other: the worker's own routes get the worker's credential from
//! `use_worker_security`, like any route under `/api/v2/worker/`.

use utoipa::OpenApi;

use crate::{api, services, storage::database};

#[derive(OpenApi)]
#[openapi(
    paths(
        api::list_workers,
        api::register_worker,
        api::update_worker,
        api::rotate_worker_token,
        api::delete_worker,
        api::worker_hello,
        api::list_library_workers,
        api::get_library_worker,
        api::grant_library_worker,
        api::get_job_policies,
        api::put_job_policies,
        api::list_library_jobs,
        api::get_library_job,
        api::approve_library_job,
        api::refuse_library_job,
        api::cancel_library_job,
        api::retry_library_job_publication,
        api::abandon_library_job_publication,
        api::search_catalogue_releases,
        api::get_catalogue_release,
        api::get_capabilities,
        api::create_request,
        api::list_requests,
        api::withdraw_request,
        api::claim_worker_jobs,
        api::heartbeat_worker_job,
        api::report_worker_job,
        api::offer_worker_delivery,
        api::worker_delivery_session,
        api::worker_delivery_chunk,
        api::commit_worker_delivery,
    ),
    components(schemas(
        database::WorkerRecord,
        services::WorkerHelloAnswer,
        services::WorkerLibraryGrant,
        services::LibraryWorker,
        services::JobPolicy,
        services::JobSummary,
        services::JobPage,
        services::RequestPage,
        services::CatalogueReleases,
        services::CatalogueRelease,
        services::CatalogueReleaseGroup,
        services::CatalogueEdition,
        services::JobDetail,
        services::JobEvent,
        services::JobRequest,
        services::JobWorker,
        services::RequestCapabilities,
        services::LibraryRequestKinds,
        services::RequestableKind,
        services::NewRequest,
        services::RequestJob,
        services::WorkerRequestView,
        services::ReleaseEdition,
        services::ReleaseTrack,
        services::WorkerJob,
        services::JobProgress,
        services::JobReport,
        services::ManifestEntry,
        services::JobDelivery,
        services::DeliveredFile,
        services::HeartbeatAnswer,
        services::ReportAnswer,
        services::DeliveryOffers,
        services::DeliveryDecision,
        services::DeliverySession,
        services::DeliveryVerdict,
        services::StagedFile,
        services::UploadOffer,
        api::GrantWorkerRequest,
        api::JobPoliciesRequest,
        api::ApproveJobRequest,
        api::ClaimJobsRequest,
        api::ClaimJobsAnswer,
        api::HeartbeatRequest,
        api::ReportRequest,
        api::DeliveryVerdicts,
    ))
)]
struct WorkerApi;

/// Merges the worker routes into the document.
pub(super) struct WorkerDocs;

impl utoipa::Modify for WorkerDocs {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        openapi.merge(WorkerApi::openapi());
    }
}
