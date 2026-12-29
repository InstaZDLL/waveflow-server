// Completing a library from MusicBrainz (RFC-032): its switch, where the pass
// stands, and what is decided of each album it compared. All of it is for the
// library's owners and managers; anyone else is answered the `404` of a
// foreign library.
import { call } from "./client";
import type { EnrichmentArtistCounts } from "./enrichment-artists";

export type EnrichmentState =
  | "applied"
  | "confident"
  | "pending"
  | "rejected"
  | "no_match";

/** In the order a manager reads them: what waits first, what is over last. */
export const ENRICHMENT_STATES: EnrichmentState[] = [
  "confident",
  "pending",
  "applied",
  "rejected",
  "no_match",
];

export type EnrichmentStatus = {
  /** Whether the operator allows it on this server. */
  available: boolean;
  /** Whether this library's titles may be sent to MusicBrainz. */
  enabled: boolean;
  /** What a match may fill: `genres`, `dates`, `covers`, `credits`. */
  fields: string[];
  /** Whether a match that leaves no doubt is applied without asking. */
  auto_apply: boolean;
  running: boolean;
  /** Asked for, and waiting for a scan to finish. */
  queued: boolean;
  pass_started_at: number | null;
  unreachable: boolean;
  albums: Record<EnrichmentState, number> & {
    total: number;
    undecided: number;
    /** The latest change among the confident ones, sent back to accept them. */
    confident_as_of: number | null;
    /** Of the confident ones, those accepted whose turn has not come. */
    accepting: number;
  };
  /**
   * The artists, compared once the albums are done. Optional as every field
   * a server of before them does not send.
   */
  artists?: EnrichmentArtistCounts;
};

export type EnrichmentRelease = {
  id: string;
  release_group_id: string | null;
  title: string | null;
  artist: string | null;
  track_count: number | null;
  date: string | null;
  country: string | null;
  original_release_date: string | null;
  genres: string[];
  /**
   * On how many of the album's tracks the release credits somebody. `null`
   * for an album compared before the server kept credits.
   */
  credited_tracks?: number | null;
};

export type EnrichmentAlbum = {
  album_id: string;
  title: string;
  artist: string | null;
  year: number | null;
  artwork_hash: string | null;
  track_count: number;
  state: EnrichmentState;
  pending_reason: string | null;
  score: number | null;
  paired_tracks: number;
  named_by_files: boolean;
  release: EnrichmentRelease | null;
  /** Whether something a match filled can be taken back. */
  filled: boolean;
  /**
   * Whether a track of the album that is there carries a credit a match gave
   * it. The server always answers it; optional here as every field a server
   * of before these credits does not send.
   */
  credited?: boolean;
  accepting: boolean;
  decided_at: number | null;
  compared_at: number;
  outdated: boolean;
};

/** What can be decided of one album. */
export type EnrichmentAct = "accept" | "reject" | "undo" | "retry";

/** How many albums one page of the list carries. */
export const ENRICHMENT_PAGE = 50;

const root = (libraryId: string) =>
  `/api/v2/libraries/${encodeURIComponent(libraryId)}/enrichment`;

export const getEnrichmentStatus = (libraryId: string) =>
  call<EnrichmentStatus>(root(libraryId));

/** Enrols the library, which starts a pass, or takes it out. */
export const setEnrichment = (libraryId: string, enabled: boolean) =>
  call<EnrichmentStatus>(root(libraryId), {
    method: "PATCH",
    body: JSON.stringify({ enabled }),
  });

export const runEnrichment = (libraryId: string) =>
  call<void>(`${root(libraryId)}/run`, { method: "POST" });

export const listEnrichmentAlbums = (
  libraryId: string,
  state: EnrichmentState,
  offset: number,
  signal?: AbortSignal,
) =>
  call<EnrichmentAlbum[]>(
    `${root(libraryId)}/albums?${new URLSearchParams({
      state,
      offset: String(offset),
      limit: String(ENRICHMENT_PAGE),
    })}`,
    { signal },
  );

export const decideEnrichmentAlbum = (
  libraryId: string,
  albumId: string,
  act: EnrichmentAct,
  /** The release being decided on, as it was shown. */
  releaseId?: string,
) =>
  call<unknown>(
    `${root(libraryId)}/albums/${encodeURIComponent(albumId)}/${act}`,
    {
      method: "POST",
      ...(act === "retry"
        ? {}
        : { body: JSON.stringify({ release_id: releaseId }) }),
    },
  );

/**
 * Accepts every album that was confident as of `asOf`, the status's
 * `confident_as_of`; the server applies them one by one.
 */
export const acceptConfidentAlbums = (libraryId: string, asOf: number) =>
  call<EnrichmentStatus>(`${root(libraryId)}/albums/accept-confident`, {
    method: "POST",
    body: JSON.stringify({ as_of: asOf }),
  });
