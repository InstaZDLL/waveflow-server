//! The `/api/v2` surface.
//!
//! Split out of `v2_foundations.rs`.

use axum::body::Body;
use axum::http::Method;
use axum::http::Request;
use axum::http::StatusCode;
use futures_util::future::BoxFuture;
use tower::ServiceExt;
use waveflow_server::auth::authentication::now_ms;
use waveflow_server::auth::security;
use waveflow_server::services::ServiceError;
use waveflow_server::services::MAX_HISTORY_LIMIT;
use waveflow_server::services::{
    ScrobbleEnvelope, ScrobbleProvider, ScrobbleTarget, ScrobbleVerdict,
};
use waveflow_server::storage::catalog::LibraryRecord;
use waveflow_server::storage::database::AccountRole;
use waveflow_server::storage::database::LibraryVisibility;

// Not every target uses every fixture, and a shared module is not dead
// code for being partly unused here.
#[allow(dead_code)]
#[path = "../support/mod.rs"]
mod support;
use support::*;

mod accounts;
mod artists;
mod body_order;
mod browse;
mod correction_patches;
mod corrections;
mod disk_folders;
mod folder_order;
mod folders;
mod libraries;
mod lookup;
mod lyrics;
mod m3u_import;
mod now_playing;
mod playlist_summaries;
mod playlist_tracks;
mod playlists;
mod queue_revision;
mod radio;
mod radio_directory;
mod scrobbling;
mod server_update;
mod tokens;
mod track_not_found;
mod transcoding_profiles;
mod user_data;
mod worker_abandon;
mod worker_automatic;
mod worker_catalogue;
mod worker_claim_delivery;
mod worker_claims;
mod worker_delivery;
mod worker_delivery_edges;
mod worker_jobs;
mod worker_offers;
mod worker_publication;
mod worker_review;
mod worker_search;
mod workers;
