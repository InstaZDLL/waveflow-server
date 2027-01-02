//! The routes and schemas of the playlists a person fills, kept apart from
//! the rest of the document only for size. Merged in before the passes that
//! state what holds of every route, as the other parts are.

use utoipa::OpenApi;

use crate::{api, services};

#[derive(OpenApi)]
#[openapi(
    paths(
        api::list_playlists,
        api::create_playlist,
        api::import_playlist,
        api::export_playlist,
        api::get_playlist,
        api::update_playlist,
        api::move_playlist_entry,
        api::remove_playlist_entry,
        api::playlist_membership,
        api::add_missing_playlist_tracks,
        api::remove_playlist_tracks,
        api::delete_playlist,
    ),
    components(schemas(
        services::PlaylistItem,
        services::PlaylistSummary,
        services::PlaylistMembership,
        services::PlaylistAddition,
        services::PlaylistRemoval,
        api::PlaylistListing,
        api::CreatePlaylistRequest,
        api::UpdatePlaylistRequest,
        api::MovePlaylistEntryRequest,
        api::RemovePlaylistEntryRequest,
        api::PlaylistTracksRequest,
    ))
)]
struct PlaylistApi;

/// Merges the playlist routes into the document.
pub(super) struct PlaylistDocs;

impl utoipa::Modify for PlaylistDocs {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        openapi.merge(PlaylistApi::openapi());
    }
}
