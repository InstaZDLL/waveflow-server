import type { Locale, useI18n } from "../../../state/i18n";

/**
 * What goes with a deleted version, as one list in the reader's language:
 * only what is set on it, each count in its own number. `null` when nothing
 * is.
 *
 * Shared by the confirmation, which reads the counts before the deletion, and
 * by the answer, which says the ones the deletion actually took: a favourite
 * set in between makes the two differ (RFC-036 decision 8).
 */
export function takenList(
  counts: { favorites: number; ratings: number; playlist_entries: number },
  locale: Locale,
  t: ReturnType<typeof useI18n>["t"],
): string | null {
  const parts: string[] = [];
  if (counts.favorites !== 0) {
    parts.push(t("duplicates.cost.favorites", { count: counts.favorites }));
  }
  if (counts.ratings !== 0) {
    parts.push(t("duplicates.cost.ratings", { count: counts.ratings }));
  }
  if (counts.playlist_entries !== 0) {
    parts.push(
      t("duplicates.cost.playlists", { count: counts.playlist_entries }),
    );
  }
  if (parts.length === 0) return null;
  return new Intl.ListFormat(locale, {
    style: "long",
    type: "conjunction",
  }).format(parts);
}
