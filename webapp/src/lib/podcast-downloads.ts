// What a podcast download's refusals mean to a reader, and how much room
// its copies take (RFC-035).

import type { PodcastEpisode } from "../api";
import type { TranslationKey } from "../state/i18n";

/**
 * The sentence for a download that was refused, from its status and `code`.
 *
 * A `409` is a share that is full, and says whose: this account's, which it
 * can make room in itself, or the one every account that is not an
 * administrator draws on. A `429` is told apart by what gives it back: a
 * moment, for the episodes waiting, or the hour.
 */
export function downloadRefusal(
  status: number | null,
  code: string | undefined,
): TranslationKey {
  if (status === 409) {
    if (code === "podcast_download_share_full")
      return "podcasts.download.accountFull";
    if (code === "podcast_downloads_share_full")
      return "podcasts.download.listenersFull";
  }
  if (status === 429) {
    return code === "podcast_downloads_hour_spent"
      ? "podcasts.download.hourSpent"
      : "podcasts.download.busy";
  }
  if (status === 404) return "podcasts.download.gone";
  return "podcasts.mutationError";
}

/**
 * The sentence for a copy that was not given back: the server could not
 * remove its file and changed nothing (`503`), or there is no longer a copy
 * this account may give back (`404`).
 */
export function removalRefusal(status: number | null): TranslationKey {
  if (status === 503) return "podcasts.download.notRemoved";
  if (status === 404) return "podcasts.download.noCopy";
  return "podcasts.mutationError";
}

/**
 * The sentence for the word a failed download left on an episode, when it
 * has one; `null` for a word shown as it is, as a feed's failures are.
 */
export function episodeErrorSentence(error: string): TranslationKey | null {
  return error === "share_exceeded" ? "podcasts.error.shareExceeded" : null;
}

const UNITS = ["kilobyte", "megabyte", "gigabyte", "terabyte"] as const;
const FALLBACK = ["kB", "MB", "GB", "TB"] as const;

/**
 * A size for a reader, in `locale`. In steps of 1,024, as the server's
 * settings are written: a share of 2 GiB reads "2 GB", not "2.15 GB".
 */
export function formatBytes(bytes: number, locale: string): string {
  let value = Math.max(0, bytes) / 1024;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  const digits = value < 10 ? 1 : 0;
  try {
    return new Intl.NumberFormat(locale, {
      style: "unit",
      unit: UNITS[unit],
      unitDisplay: "short",
      maximumFractionDigits: digits,
    }).format(value);
  } catch {
    return `${value.toFixed(digits)} ${FALLBACK[unit]}`;
  }
}

/**
 * Whether an open channel is worth reading again soon: an episode of it is
 * downloading, or one was asked for a moment ago and has not been seen to
 * start. `asked` forgets what has started, ended or waited long enough.
 */
export function awaitsDownload(
  episodes: Pick<PodcastEpisode, "id" | "status">[] | undefined,
  asked: Map<string, number>,
  now: number,
): boolean {
  let waiting = false;
  for (const episode of episodes ?? []) {
    if (episode.status === "downloading") waiting = true;
    if (episode.status === "downloading" || episode.status === "completed") {
      asked.delete(episode.id);
    }
  }
  for (const [id, until] of asked) {
    if (now > until) asked.delete(id);
  }
  return waiting || asked.size > 0;
}
