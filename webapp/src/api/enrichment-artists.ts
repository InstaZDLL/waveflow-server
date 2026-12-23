// A library's artists compared with MusicBrainz (RFC-032 decision 5): what
// was found for each, and what its owners and managers decide of it. An
// artist is never accepted by the server on its own.
import { call } from "./client";
import type { EnrichmentAct, EnrichmentStatus } from "./enrichment";

export type EnrichmentArtistState =
  | "pending"
  | "accepted"
  | "rejected"
  | "no_match";

/** In the order a manager reads them: what waits first. */
export const ENRICHMENT_ARTIST_STATES: EnrichmentArtistState[] = [
  "pending",
  "accepted",
  "rejected",
  "no_match",
];

/** An artist as MusicBrainz has it. */
export type MusicBrainzArtist = {
  id: string;
  name: string;
  /** What MusicBrainz says to tell it from another of the same name. */
  disambiguation: string | null;
  /** `Person`, `Group`… as MusicBrainz words it. */
  kind: string | null;
  /** An ISO 3166-1 code. */
  country: string | null;
  area: string | null;
  /** `YYYY`, `YYYY-MM` or `YYYY-MM-DD`. */
  begin_date: string | null;
  end_date: string | null;
  genres: string[];
};

export type EnrichmentArtist = {
  artist_id: string;
  name: string;
  state: EnrichmentArtistState;
  candidate: MusicBrainzArtist | null;
  /** How many matched albums credit that artist alone, under this name. */
  album_evidence: number;
  named_by_files: boolean;
  score: number | null;
  compared_at: number;
  updated_at: number;
  decided_at: number | null;
};

export type EnrichmentArtistCounts = Record<EnrichmentArtistState, number> & {
  total: number;
  undecided: number;
  /** Of the pending ones, those accepting together takes. */
  credited: number;
  /** What names those very artists; `null` with none. */
  credited_token: string | null;
};

const root = (libraryId: string) =>
  `/api/v2/libraries/${encodeURIComponent(libraryId)}/enrichment/artists`;

export const listEnrichmentArtists = (
  libraryId: string,
  state: EnrichmentArtistState,
  offset: number,
  limit: number,
  signal?: AbortSignal,
) =>
  call<EnrichmentArtist[]>(
    `${root(libraryId)}?${new URLSearchParams({
      state,
      offset: String(offset),
      limit: String(limit),
    })}`,
    { signal },
  );

export const decideEnrichmentArtist = (
  libraryId: string,
  artistId: string,
  act: EnrichmentAct,
  /**
   * The row that was shown. A decision names the MusicBrainz artist it is
   * about; looking again names the whole row, its state and its moment too,
   * so that a decision taken since is not forgotten in its place.
   */
  shown: {
    state: EnrichmentArtistState;
    musicbrainzId?: string;
    updatedAt: number;
  },
) =>
  call<unknown>(`${root(libraryId)}/${encodeURIComponent(artistId)}/${act}`, {
    method: "POST",
    body: JSON.stringify(
      act === "retry"
        ? {
            state: shown.state,
            musicbrainz_id: shown.musicbrainzId ?? null,
            updated_at: shown.updatedAt,
          }
        : { musicbrainz_id: shown.musicbrainzId },
    ),
  });

/**
 * Accepts the pending artists a matched album vouches for: those `token`
 * names, the status's `artists.credited_token`, or nobody if they are no
 * longer those. The server asks nothing of MusicBrainz, and answers the
 * status after.
 */
export const acceptCreditedArtists = (libraryId: string, token: string) =>
  call<EnrichmentStatus>(`${root(libraryId)}/accept-credited`, {
    method: "POST",
    body: JSON.stringify({ token }),
  });
