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

/** Where a download stands, for the line and the bar an episode shows. */
export type DownloadStanding =
  /** Accepted, and behind another: nothing has been asked of its host yet. */
  | { kind: "waiting" }
  /** Arriving from a host that did not say how much there is. */
  | { kind: "arriving"; received: number }
  /** Arriving, and this far through: a share between 0 and 1. */
  | { kind: "measured"; received: number; share: number };

/**
 * Where the download of an episode stands, from what the server says has
 * arrived; `null` for an episode that is not downloading.
 *
 * A total of nothing, or smaller than what has arrived, is a host that said
 * the wrong thing: the download is then shown as one of unknown length
 * rather than past its end.
 */
export function downloadStanding(
  episode: Pick<
    PodcastEpisode,
    "status" | "downloaded_bytes" | "download_total_bytes"
  >,
): DownloadStanding | null {
  if (episode.status !== "downloading") return null;
  const received = episode.downloaded_bytes;
  if (received === undefined) return { kind: "waiting" };
  const total = episode.download_total_bytes;
  if (total === undefined || total <= 0 || received > total) {
    return { kind: "arriving", received };
  }
  return { kind: "measured", received, share: received / total };
}

/** A share between 0 and 1 as a whole percentage, in `locale`. */
export function formatShare(share: number, locale: string): string {
  // Rounded down: a download reads 100 % only once every byte has arrived.
  // A hair is added first: 0.29 times 100 is a little under 29 in binary.
  const whole =
    Math.floor(Math.min(1, Math.max(0, share)) * 100 + 1e-9) / 100;
  try {
    return new Intl.NumberFormat(locale, {
      style: "percent",
      maximumFractionDigits: 0,
    }).format(whole);
  } catch {
    return `${Math.round(whole * 100)}%`;
  }
}
