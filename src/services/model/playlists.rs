//! Playlists, what an import made of a playlist file, and what an update may
//! clear.

use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::catalog::SongItem;
use crate::library::playlist_file::TextEncoding;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PlaylistItem {
    pub id: Uuid,
    /// Whose playlist it is. A reader may be shown another account's public
    /// playlist beside its own (RFC-020 decision 2), and only the owner may
    /// change one.
    pub owner_id: Uuid,
    pub owner_username: String,
    pub name: String,
    pub comment: Option<String>,
    pub public: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub songs: Vec<SongItem>,
}

impl PlaylistItem {
    /// What a listing says of this playlist, counted from the songs it holds.
    ///
    /// The same numbers a [`PlaylistSummary`] read straight from the database
    /// carries: a client shown one in a listing and the other on opening sees
    /// the count and the duration agree.
    pub fn summary(&self) -> PlaylistSummary {
        PlaylistSummary {
            id: self.id,
            owner_id: self.owner_id,
            owner_username: self.owner_username.clone(),
            name: self.name.clone(),
            comment: self.comment.clone(),
            public: self.public,
            created_at: self.created_at,
            updated_at: self.updated_at,
            song_count: self.songs.len() as i64,
            duration_ms: self.songs.iter().map(|song| song.duration_ms).sum(),
            duration_seconds: self.songs.iter().map(|song| song.duration_ms / 1000).sum(),
        }
    }
}

/// A playlist as a listing shows it: counted, not loaded.
///
/// A listing of every playlist with every track in it costs the reader the
/// whole of every list to learn how long each one is — 2.6 MB of JSON and
/// some 100,000 elements in the web client for an account with a few large
/// ones. A summary carries the count and the duration of the tracks **this
/// reader** can see, the rule [`PlaylistItem`] applies when it resolves them,
/// and the tracks are asked for when one playlist is opened.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PlaylistSummary {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub owner_username: String,
    pub name: String,
    pub comment: Option<String>,
    pub public: bool,
    pub created_at: i64,
    pub updated_at: i64,
    /// Entries this reader can play: a track in a library it cannot reach,
    /// or one whose file is gone, is not counted. A track listed twice counts
    /// twice.
    pub song_count: i64,
    /// The total length of those entries.
    pub duration_ms: i64,
    /// The same total as Subsonic counts it, each entry's length in whole
    /// seconds and then summed, so `getPlaylists` answers exactly what it did
    /// when it added up the songs itself.
    #[serde(skip)]
    pub duration_seconds: i64,
}

/// What an import made of a playlist file, and what it could not.
///
/// The unresolved list is the point of this type. An import that silently
/// produced a shorter playlist would be worse than one that refused: the
/// listener has no way to know a third of a collection stayed behind. So every
/// entry the catalogue could not answer for comes back with its line, its text
/// as written and why — and a caller can ask for the whole answer *before*
/// anything is created, which is what `dry_run` is for.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PlaylistImport {
    /// The playlist as created, or `None` for a dry run.
    pub playlist: Option<PlaylistItem>,
    /// The name used, from the request or from the file's own `#PLAYLIST`.
    pub name: String,
    /// How the bytes were read as text, by the encoding's WHATWG name in lower
    /// case: `utf-8`, `utf-16le`, `windows-1252`, `shift_jis`, `gbk`… A file
    /// that announced itself as UTF-8 and came back anything else has been
    /// read, not mangled in silence.
    #[schema(value_type = String, example = "utf-8")]
    pub encoding: TextEncoding,
    /// Targets the file named, resolved or not.
    pub entries: usize,
    /// Tracks the playlist holds, or would hold.
    pub resolved: usize,
    pub unresolved: Vec<UnresolvedEntry>,
}

/// One target the import could not turn into a track.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UnresolvedEntry {
    /// One-based line in the file, so the report can be read against it.
    pub line: usize,
    /// The target as written.
    pub entry: String,
    /// Its `#EXTINF` text, when the file carried one.
    pub title: Option<String>,
    pub reason: UnresolvedReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum UnresolvedReason {
    /// No path and no credit in this catalogue matched.
    NoMatch,
    /// Several tracks matched and nothing in the entry chooses between them.
    /// Importing the first would be a guess wearing the look of a result.
    Ambiguous,
    /// The target is not a path into a library — a web radio, most often.
    NotAPath,
    /// It resolved to a track the playlist already holds.
    ///
    /// No longer produced: a playlist holds a track as many times as it is
    /// listed (RFC-020 decision 1), so a file naming one twice is imported
    /// with both copies. Kept in the schema so that a client generated against
    /// it still reads every value it was told to expect.
    Duplicate,
}

/// Optional fields a playlist update may blank out. See [`ShareClear`](crate::services::ShareClear).
#[derive(Debug, Clone, Copy, Default)]
pub struct PlaylistClear {
    pub comment: bool,
    /// Drop the existing track list before applying `add`, which turns an
    /// update into a replacement. Subsonic's `createPlaylist` needs it: given a
    /// `playlistId`, its `songId` values are the whole playlist rather than
    /// additions to it. The native surface does not expose it.
    pub tracks: bool,
}
