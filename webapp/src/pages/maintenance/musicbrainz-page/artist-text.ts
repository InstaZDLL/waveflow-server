// What an artist says about its candidate on the review page, kept apart
// from the components so it can be tested without drawing them.

import {
  ApiError,
  type EnrichmentAct,
  type EnrichmentArtist,
  type EnrichmentArtistState,
} from "../../../api";
import type { TranslationKey } from "../../../state/i18n";

export const ARTIST_STATE_LABEL: Record<EnrichmentArtistState, TranslationKey> =
  {
    pending: "mb.state.pending",
    accepted: "mb.state.accepted",
    rejected: "mb.state.rejected",
    no_match: "mb.state.no_match",
  };

/**
 * What can be decided of an artist. An accepted one is undone, which refuses
 * it; one nothing was found for can only be looked at again. Accepting reads
 * the artist's record and looking again searches for it: neither is offered
 * where the server would refuse to ask MusicBrainz.
 */
export function artistActs(
  artist: EnrichmentArtist,
  mayAsk: boolean,
): EnrichmentAct[] {
  return artistActsIn(artist).filter(
    (act) => mayAsk || act === "reject" || act === "undo",
  );
}

function artistActsIn(artist: EnrichmentArtist): EnrichmentAct[] {
  if (!artist.candidate) return ["retry"];
  switch (artist.state) {
    case "pending":
      return ["accept", "reject", "retry"];
    case "accepted":
      return ["undo", "retry"];
    case "rejected":
      return ["accept", "retry"];
    default:
      return ["retry"];
  }
}

/** What the server said when something was not done to an artist. */
export function artistRefusal(cause: unknown): TranslationKey {
  if (!(cause instanceof ApiError)) return "mb.failed";
  if (cause.code === "enrichment_off") return "mb.off";
  if (cause.code === "enrichment_unfit") return "mb.artists.unfit";
  if (cause.status === 503) return "mb.unreachable";
  // Decided from another screen, or changed by a scan or a pass meanwhile.
  if (cause.status === 409 || cause.status === 404) return "mb.artists.moved";
  return "mb.failed";
}

/**
 * The same for the artists accepted together: refused as moved, they are no
 * longer the ones that were counted, and none was accepted.
 */
export function batchRefusal(cause: unknown): TranslationKey {
  if (cause instanceof ApiError && cause.code === "enrichment_moved") {
    return "mb.artists.batchMoved";
  }
  return artistRefusal(cause);
}
