//! The routes and schemas of the MusicBrainz enrichment (RFC-032), kept apart
//! from the rest of the document only for size, as the workers' are, and
//! merged in at the same point.

use utoipa::OpenApi;

use crate::{api, services};

#[derive(OpenApi)]
#[openapi(
    paths(
        api::enrichment_status,
        api::set_enrichment,
        api::run_enrichment,
        api::enrichment_albums,
        api::accept_confident_albums,
        api::accept_enrichment_album,
        api::reject_enrichment_album,
        api::undo_enrichment_album,
        api::retry_enrichment_album,
        api::enrichment_artists,
        api::accept_credited_artists,
        api::accept_enrichment_artist,
        api::reject_enrichment_artist,
        api::undo_enrichment_artist,
        api::retry_enrichment_artist,
    ),
    components(schemas(
        api::SetEnrichmentRequest,
        api::DecideEnrichmentRequest,
        api::AcceptConfidentRequest,
        api::DecideEnrichmentArtistRequest,
        api::RetryEnrichmentArtistRequest,
        api::AcceptCreditedArtistsRequest,
        services::EnrichmentStatus,
        services::EnrichmentAlbumCounts,
        services::AlbumDecisionState,
        services::EnrichmentAlbum,
        services::EnrichmentRelease,
        services::EnrichmentArtistCounts,
        services::ArtistDecisionState,
        services::EnrichmentArtist,
        services::MusicBrainzArtist,
    ))
)]
struct EnrichmentApi;

/// Merges the enrichment's routes into the document.
pub(super) struct EnrichmentDocs;

impl utoipa::Modify for EnrichmentDocs {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        openapi.merge(EnrichmentApi::openapi());
    }
}
