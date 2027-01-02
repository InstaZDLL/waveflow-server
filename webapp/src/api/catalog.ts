import type { ReleaseGroup } from "../lib/discography";
import { call, request } from "./client";
import type { ClipSummary } from "./clip";
import type { MusicBrainzArtist } from "./enrichment-artists";
import { collect, scoped } from "./paging";

export type Album = {
  id: string;
  library_id: string;
  title: string;
  artist: string | null;
  artist_id: string | null;
  artwork_hash: string | null;
  year: number | null;
  starred_at: number | null;
  user_rating: number | null;
  /**
   * The discography section the server files the album under (RFC-022
   * decision 2). Optional so an older server parses; absent reads as an album.
   */
  release_group?: ReleaseGroup;
};

export type Song = {
  id: string;
  library_id: string;
  album_id: string | null;
  title: string;
  album: string | null;
  artist: string | null;
  artist_id: string | null;
  /**
   * Every credited artist, in tag order: the structured form of `artist`,
   * which stays the display string. On the wire since `SongItem` gained it;
   * declared here so each name can link to its own page. Optional, so a mock
   * that leaves it out is a track credited by its display string alone.
   */
  artists?: Array<{ id: string; name: string }>;
  artwork_hash: string | null;
  duration_ms: number;
  track: number | null;
  disc: number | null;
  starred_at: number | null;
  user_rating: number | null;
  /**
   * What the file is, as the scan read it.
   *
   * Every one of these has been on the wire since `SongItem` gained it and
   * was simply not declared here. `the_technical_fields_reach_the_wire_and_match_the_file`
   * asserts them against the bytes of the file itself, which is the only
   * side that can: these declarations are claims about the server, and the
   * mocks in this client are built from them, so a mock can never contradict
   * one.
   *
   * Optional where a format has nothing to report — `bit_depth` on a lossy
   * codec, `bitrate` on a container the reader could not measure — rather
   * than zero, which would be a measurement.
   */
  codec: string | null;
  suffix: string;
  size: number;
  bitrate: number | null;
  sample_rate: number | null;
  channels: number | null;
  bit_depth: number | null;
  /**
   * The versions of this track (RFC-036 decision 6): the same recording in
   * another file. `version_of` names the version that stands for the group,
   * `null` on that version itself, and `version_count` says how many the
   * group holds, 1 for a track alone. Optional, so a mock that leaves them
   * out is a track with no other version.
   */
  version_of?: string | null;
  version_count?: number;
  /**
   * ReplayGain as tagged: decibel gains and linear peaks, `null` where the
   * file carries none. On the wire since `SongItem` gained them; declared here
   * for the player (RFC-022 decision 1), and optional so a mock that leaves
   * them out is a track with no tags rather than a type error.
   */
  replay_gain_track_gain?: number | null;
  replay_gain_track_peak?: number | null;
  replay_gain_album_gain?: number | null;
  replay_gain_album_peak?: number | null;
  /**
   * The track's music video, when the scan found one beside it, or `null`
   * (RFC-029 decision 8). Optional, so a mock that leaves it out is a track
   * with no clip.
   */
  clip?: ClipSummary | null;
};

export type AlbumDetail = Album & { songs: Song[] };

export type Artist = {
  id: string;
  name: string;
  album_count: number;
  artwork_hash: string | null;
};

/** Where one enriched field came from — RFC-011 decision 11. */
export type EnrichmentSource = {
  /** As `WAVEFLOW_METADATA_PROVIDERS` spells it: `lastfm`, `deezer`. */
  provider: string;
  /** When the provider gave this answer, in epoch milliseconds. */
  fetched_at: number;
};

/**
 * What the server learned about an artist from outside the library.
 *
 * `pending` means a provider has not answered yet, `none` that every one
 * answered with nothing, `disabled` that none is configured. The page asks
 * again while `pending`, a bounded number of times.
 */
export type ArtistEnrichment = {
  state: "disabled" | "pending" | "ready" | "none";
  bio: {
    summary: string | null;
    full: string | null;
    source: EnrichmentSource;
  } | null;
  image: { artwork_hash: string; source: EnrichmentSource } | null;
  /**
   * The automatic banner and its provider (RFC-014), present only while it is
   * the banner shown. Optional so an older server parses.
   */
  banner?: { artwork_hash: string; source: EnrichmentSource } | null;
  similar: { artists: Artist[]; source: EnrichmentSource } | null;
  /**
   * The MusicBrainz artist an owner or a manager of the library accepted for
   * this one (RFC-032). Optional so an older server parses.
   */
  musicbrainz?: MusicBrainzArtist | null;
};

/** Which of an artist's two hand-chosen images (RFC-013). */
export type ArtistImageKind = "portrait" | "banner";

/** Where a chosen image came from, and when it was chosen. */
export type ImageChoice = {
  source: "upload" | "deezer";
  set_at: number;
};

export type ArtistDetail = Artist & {
  /** The library the artist belongs to: whose owners may choose its images. */
  library_id: string;
  albums: Album[];
  /**
   * Albums a track of which credits the artist, by someone else (RFC-022
   * decision 3). Present on the artist page only; optional so an older
   * server parses.
   */
  appears_on?: Album[];
  /** Always present on the native page; optional so an older server parses. */
  enrichment?: ArtistEnrichment;
  /** The banner chosen by hand, absent when none was. */
  banner_hash?: string;
  /** What was chosen by hand, kind by kind; absent when nothing was. */
  image_choice?: { portrait?: ImageChoice; banner?: ImageChoice };
};

export type SearchResult = {
  artists: Artist[];
  albums: Album[];
  songs: Song[];
};

/**
 * The orders `GET /api/v2/albums` accepts, spelled as the server does — the
 * vocabulary is `AlbumOrder` in `src/services/mod.rs`, shared with the Subsonic
 * `type` parameter.
 *
 * Four of these also *filter*: `frequent`, `recent` and `starred` answer only
 * the albums that have a play count, a last play or a star, and `byYear` only
 * those carrying a year. The header count is read off the response for that
 * reason, rather than assumed to be the size of the catalogue.
 *
 * `random` is deliberately absent. It is `ORDER BY RANDOM()` under a `LIMIT`,
 * so each page of `collect` is an independent draw and the assembled list would
 * both repeat and omit albums past the first page.
 */
export type AlbumSort =
  | "alphabeticalByName"
  | "alphabeticalByArtist"
  | "newest"
  | "recent"
  | "frequent"
  | "starred"
  | "byYear";

/**
 * How a song listing is ordered.
 *
 * A subset of what the server accepts, as `AlbumSort` is: `highest`,
 * `random` and `byGenre` exist on the wire and have their own screens here,
 * so offering them in this menu would give two ways to ask one question.
 *
 * `alphabeticalByAlbum` is the one an album listing has no use for: sleeve
 * order across the catalogue, album then disc then track.
 */
export type SongSort =
  | "alphabeticalByName"
  | "alphabeticalByArtist"
  | "alphabeticalByAlbum"
  | "newest"
  | "recent"
  | "frequent"
  | "starred"
  | "byYear";

/**
 * How many songs one page of the listing carries.
 *
 * Exported because the page that reads it has to know when a short answer
 * means the end — a page of fewer than this is the last one.
 */
export const SONG_PAGE = 200;

/**
 * One page of the catalogue's songs, in the requested order.
 *
 * **Paged, where `listAlbums` and `listArtists` use `collect` and fetch
 * everything.** That difference is the whole reason this is not one more
 * one-liner beside them: a `Song` carries 44 fields, and a library has an
 * order of magnitude more tracks than albums. Collecting a twenty-thousand
 * track catalogue would pull tens of megabytes through a phone to draw the
 * first screenful, and would make the server's own pagination decorative.
 */
export const listSongs = (
  sort: SongSort,
  libraryId: string | undefined,
  offset: number,
  limit = SONG_PAGE,
  signal?: AbortSignal,
) =>
  call<Song[]>(
    `/api/v2/songs?${new URLSearchParams(
      scoped(libraryId, {
        sort,
        offset: String(offset),
        limit: String(limit),
      }),
    )}`,
    { signal },
  );

/** Albums in the requested order, scoped to `libraryId` when one is given. */
export const listAlbums = (sort?: AlbumSort, libraryId?: string) =>
  collect<Album>("/api/v2/albums", scoped(libraryId, sort ? { sort } : {}));

/**
 * The albums added last, `limit` of them: one page, for a glance. The
 * listing above reads the whole catalogue, which a shelf of six has no use
 * for.
 */
export const listNewestAlbums = (limit: number, libraryId?: string) =>
  call<Album[]>(
    `/api/v2/albums?${new URLSearchParams(
      scoped(libraryId, { sort: "newest", limit: String(limit), offset: "0" }),
    )}`,
  );

export const getAlbum = (id: string) =>
  call<AlbumDetail>(`/api/v2/albums/${id}`);

/** Artists, scoped to `libraryId` when one is given. */
export const listArtists = (libraryId?: string) =>
  collect<Artist>("/api/v2/artists", scoped(libraryId));

export const getArtist = (id: string) =>
  call<ArtistDetail>(`/api/v2/artists/${id}`);

/**
 * Chooses an artist's portrait or banner from an image file (RFC-013): sent as
 * its own bytes, recognised by the server from them. Answers the artist page.
 */
export const setArtistImage = (
  artistId: string,
  kind: ArtistImageKind,
  file: Blob,
) =>
  call<ArtistDetail>(`/api/v2/artists/${artistId}/image/${kind}`, {
    method: "PUT",
    body: file,
    headers: { "content-type": "application/octet-stream" },
  });

/**
 * A Deezer artist offered as the portrait (RFC-013 decision 4). No picture
 * URL: the preview is fetched and held by the server, and shown from it.
 */
export type ArtistImageCandidate = {
  deezer_id: number;
  name: string;
  fans?: number;
  /** The preview, in the artwork store. */
  artwork_hash: string;
};

/**
 * Deezer's artists for `query`, previewed by the server. `404` where Deezer
 * is not configured, `429` while this account's previous search is still
 * fetching. The same query is answered from the stored search for an hour.
 */
export const getArtistImageCandidates = (artistId: string, query: string) =>
  call<ArtistImageCandidate[]>(
    `/api/v2/artists/${artistId}/image/candidates?q=${encodeURIComponent(query)}`,
  );

/**
 * Makes the preview a live search offered for `deezerId` the portrait. `422`
 * once the search has expired.
 */
export const pickDeezerPortrait = (artistId: string, deezerId: number) =>
  call<ArtistDetail>(`/api/v2/artists/${artistId}/image/portrait/deezer`, {
    method: "PUT",
    body: JSON.stringify({ deezer_id: deezerId }),
  });

/** Goes back to the automatic image: the fetched portrait, or no banner. */
export const removeArtistImage = async (
  artistId: string,
  kind: ArtistImageKind,
): Promise<void> => {
  await request(`/api/v2/artists/${artistId}/image/${kind}`, {
    method: "DELETE",
  });
};

/**
 * The albums credited to an artist, without the artist's page.
 *
 * Not {@link getArtist}, whose answer carries the artist's enrichment: asking
 * for it schedules a provider fill, which an album page listing the artist's
 * other records has no reason to cause.
 */
export const listArtistAlbums = (id: string) =>
  call<Album[]>(`/api/v2/artists/${id}/albums`);

/** An artist’s tracks, record by record from the oldest: every page of them. */
export const listArtistSongs = (id: string) =>
  collect<Song>(`/api/v2/artists/${id}/songs`, {});

/**
 * An artist’s most played tracks, for this account.
 *
 * Its own request rather than a field on {@link getArtist}: the artist page
 * already holds its albums from one cached answer, and this list changes every
 * time something is played while that one does not.
 *
 * The server counts from local listening history and leaves out what has never
 * been played, so a fresh account gets an empty list — which is the true
 * answer, not a missing feature.
 */
export const artistTopSongs = (id: string, limit = 10) =>
  call<Song[]>(
    `/api/v2/artists/${id}/top-songs?${new URLSearchParams({ limit: String(limit) })}`,
  );

/**
 * Search, scoped to `libraryId` when one is given.
 *
 * Takes a `signal` because the search box asks on every keystroke now. `call`
 * already spreads its `init` into `fetch`, so this needed no plumbing — the
 * parameter only makes the abandonment sayable from a query function.
 *
 * It saves the server work rather than protecting the screen: a stale answer
 * could not be shown anyway, because every needle is its own cache key and
 * what the page renders is the entry for the needle it is on.
 */
export const search = (
  query: string,
  libraryId?: string,
  signal?: AbortSignal,
  /** How many of each kind at most; the server's hundred when left out. */
  limit?: number,
) =>
  call<SearchResult>(
    `/api/v2/search?${new URLSearchParams(
      scoped(libraryId, {
        q: query,
        ...(limit ? { limit: String(limit) } : {}),
      }),
    )}`,
    { signal },
  );

/** The most the library answers of each kind in one search. */
export const SEARCH_MAX = 500;

export const getTrack = (id: string) => call<Song>(`/api/v2/tracks/${id}`);

/** The most ids of one kind the server reads in one lookup. */
const LOOKUP_MAX = 500;

/**
 * The tracks with these ids, in the order asked, a batch at a time: a page
 * that names what a list of ids points at asked for each on its own, and a
 * thousand favourites were a thousand requests. A track that is gone, or that
 * this account may no longer reach, is left out by the server; a request that
 * fails is an error, never a list quietly made shorter.
 */
export async function getTracks(ids: readonly string[]): Promise<Song[]> {
  const batches: string[][] = [];
  for (let from = 0; from < ids.length; from += LOOKUP_MAX) {
    batches.push(ids.slice(from, from + LOOKUP_MAX));
  }
  const answers = await Promise.all(
    batches.map((tracks) =>
      call<{ tracks: Song[] }>("/api/v2/catalog/lookup", {
        method: "POST",
        body: JSON.stringify({ tracks }),
      }),
    ),
  );
  const found = new Map(
    answers.flatMap((answer) => answer.tracks.map((song) => [song.id, song])),
  );
  return ids.flatMap((id) => found.get(id) ?? []);
}

export type Genre = {
  name: string;
  song_count: number;
  album_count: number;
};

/** Genre summaries, scoped to `libraryId` when one is given. */
export const listGenres = (libraryId?: string) =>
  call<Genre[]>(`/api/v2/genres?${new URLSearchParams(scoped(libraryId))}`);

/** Songs of one genre, scoped to `libraryId` when one is given. */
export const listGenreSongs = (genre: string, libraryId?: string) =>
  collect<Song>("/api/v2/songs/by-genre", scoped(libraryId, { genre }));

/** Request a random selection of songs, optionally scoped by genre and library. */
export const listRandomSongs = (
  limit = 100,
  genre?: string,
  libraryId?: string,
) => {
  const query = new URLSearchParams(
    scoped(libraryId, { limit: String(limit) }),
  );
  if (genre) query.set("genre", genre);
  return call<Song[]>(`/api/v2/songs/random?${query}`);
};

export function formatDuration(ms: number): string {
  const total = Math.round(ms / 1000);
  const minutes = Math.floor(total / 60);
  const seconds = total % 60;
  return `${minutes}:${seconds.toString().padStart(2, "0")}`;
}
