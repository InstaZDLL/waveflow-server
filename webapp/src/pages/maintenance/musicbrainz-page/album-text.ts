// What an album says about its match on the review page, kept apart from the
// components so it can be tested without drawing them.

import {
  ApiError,
  type EnrichmentAct,
  type EnrichmentAlbum,
  type EnrichmentRelease,
  type EnrichmentState,
} from "../../../api";
import type { TranslationKey } from "../../../state/i18n";

export const STATE_LABEL: Record<EnrichmentState, TranslationKey> = {
  confident: "mb.state.confident",
  pending: "mb.state.pending",
  applied: "mb.state.applied",
  rejected: "mb.state.rejected",
  no_match: "mb.state.no_match",
};

/** Why an album that could have been sure waits for someone. */
export const REASON_LABEL: Record<string, TranslationKey> = {
  no_longer_confident: "mb.reason.noLongerConfident",
  dated_earlier: "mb.reason.datedEarlier",
};

/**
 * What can be decided of an album. An album that still shows what an earlier
 * match filled is undone rather than refused: the two do the same, and one
 * button says what becomes of the fields. One nothing was found for can only
 * be looked at again. What asks MusicBrainz is not offered where the server
 * would refuse it: the library, or the server, has it switched off.
 */
export function actsOn(
  album: EnrichmentAlbum,
  mayAsk: boolean,
): EnrichmentAct[] {
  return actsIn(album).filter(
    (act) => mayAsk || act === "reject" || act === "undo",
  );
}

function actsIn(album: EnrichmentAlbum): EnrichmentAct[] {
  const takenBack: EnrichmentAct[] =
    album.filled || album.state === "applied" ? ["undo"] : [];
  switch (album.state) {
    case "confident":
    case "pending":
      return [
        "accept",
        ...(takenBack.length ? takenBack : (["reject"] as const)),
        "retry",
      ];
    case "applied":
      return [...takenBack, "retry"];
    case "rejected":
      return album.release ? ["accept", "retry"] : ["retry"];
    default:
      return ["retry"];
  }
}

/**
 * Whether the row of an album names credits among what its match gives.
 *
 * Of an applied album, the credits its tracks carry; of one that waits,
 * those its release has for them. They are not the same thing: an album
 * applied before credits were kept is given them by a later pass, and its
 * release may be gone by then. A waiting album compared before the server
 * counted them answers `null`, which says nothing either way, and nothing is
 * then claimed for it.
 */
export function namesCredits(album: EnrichmentAlbum): boolean {
  return album.state === "applied"
    ? Boolean(album.credited)
    : Boolean(album.release?.credited_tracks);
}

/**
 * What the release gives to the fields the files leave empty, of those the
 * operator lets a match fill.
 *
 * `credits` is how to say that it credits somebody on the album's tracks,
 * and is passed only when it does: the caller knows whether the tracks carry
 * credits, or whether the release has some for them. Without the word, a
 * match that gives credits and nothing else would read as one that gives
 * nothing.
 */
export function wouldFill(
  release: EnrichmentRelease,
  fields: string[],
  credits?: string,
): string[] {
  const facts: string[] = [];
  if (fields.includes("dates") && release.original_release_date) {
    facts.push(release.original_release_date);
  }
  if (fields.includes("genres")) facts.push(...release.genres);
  if (credits && fields.includes("credits")) facts.push(credits);
  return facts;
}

/**
 * The country a release came out in, as MusicBrainz codes it. Its own codes
 * for a whole continent or the world, `XE` or `XW`, are not a country anyone
 * would read as one: Kosovo's `XK` is the only such code that is.
 */
export function releaseCountry(release: EnrichmentRelease): string | null {
  const code = release.country;
  return code?.startsWith("X") && code !== "XK" ? null : code;
}

export function releasePage(id: string): string {
  return `https://musicbrainz.org/release/${encodeURIComponent(id)}`;
}

/** What the server said when something was not done. */
export function refusal(cause: unknown): TranslationKey {
  if (!(cause instanceof ApiError)) return "mb.failed";
  if (cause.code === "enrichment_off") return "mb.off";
  if (cause.code === "enrichment_unfit") return "mb.unfit";
  if (cause.status === 503) return "mb.unreachable";
  // Decided from another screen, or changed by a scan or a pass meanwhile.
  if (cause.status === 409 || cause.status === 404) return "mb.moved";
  return "mb.failed";
}
