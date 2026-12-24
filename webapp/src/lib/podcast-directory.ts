// What the podcast directory's refusals mean to a reader (RFC-034).

import type { TranslationKey } from "../state/i18n";

/** The directory's genres, by the number it gives them. */
export const GENRE_NAMES: Readonly<Record<number, TranslationKey>> = {
  1301: "podcasts.genre.arts",
  1303: "podcasts.genre.comedy",
  1304: "podcasts.genre.education",
  1305: "podcasts.genre.kids",
  1309: "podcasts.genre.tvFilm",
  1310: "podcasts.genre.music",
  1314: "podcasts.genre.religion",
  1318: "podcasts.genre.technology",
  1321: "podcasts.genre.business",
  1324: "podcasts.genre.society",
  1483: "podcasts.genre.fiction",
  1487: "podcasts.genre.history",
  1488: "podcasts.genre.trueCrime",
  1489: "podcasts.genre.news",
  1502: "podcasts.genre.leisure",
  1511: "podcasts.genre.government",
  1512: "podcasts.genre.health",
  1533: "podcasts.genre.science",
  1545: "podcasts.genre.sports",
};

/**
 * The sentence for a refusal of the directory, from its status and `code`.
 *
 * A `429` is told apart by what gives it back: a moment, for a budget or a
 * slot, or the hour, for the subscriptions an account or the instance may
 * make. A `409` says which list is full, except `conflict`: the show's feed
 * changed while it was fetched, and asking again is the answer.
 */
export function directoryRefusal(
  status: number | null,
  code: string | undefined,
): TranslationKey {
  if (status === 429) {
    return code === "podcast_subscriptions_spent" ||
      code === "podcast_subscriptions_hour_spent"
      ? "podcasts.discover.hourSpent"
      : "podcasts.discover.busy";
  }
  if (status === 409) {
    if (code === "podcast_account_full") return "podcasts.discover.accountFull";
    if (code === "podcast_list_full" || code === "podcast_accounts_share_full")
      return "podcasts.discover.full";
    return "podcasts.discover.changed";
  }
  if (status === 422) return "podcasts.refused";
  if (status === 404) return "podcasts.discover.gone";
  return "podcasts.discover.unreached";
}

/** The country a two-letter code names, in `locale`; the code when unknown. */
export function countryName(code: string, locale: string): string {
  const upper = code.toUpperCase();
  try {
    return (
      new Intl.DisplayNames([locale], { type: "region" }).of(upper) ?? upper
    );
  } catch {
    return upper;
  }
}
