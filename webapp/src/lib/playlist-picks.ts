/**
 * What the "add to a playlist" window knows of one playlist and the tracks it
 * was opened for, and what a press on that playlist does. No React in it.
 */
export type Hold = {
  /** How many of the tracks the playlist holds. */
  held: number;
  /**
   * Those this window put there, and so what a second press takes back. Empty
   * once taken back, and for a playlist this window has not touched.
   */
  added: readonly string[];
};

export const NOT_HELD: Hold = { held: 0, added: [] };

/** A press adds what is missing, or takes these tracks back. */
export type Press = { add: true } | { add: false; tracks: readonly string[] };

/** Whether the playlist's tick is on, off, or half. */
export function ticked(hold: Hold, total: number): boolean | "mixed" {
  if (hold.held <= 0) return false;
  return hold.held >= total ? true : "mixed";
}

/**
 * What a press on the playlist does, or `null` for nothing.
 *
 * For one track the tick is a plain switch: in the playlist, or out of it. For
 * an album or an artist it is not: a playlist may have held some of their
 * tracks long before, put there by hand, and taking out the whole set would
 * take those too. So a second press takes back what this window added and no
 * more, and a playlist that already held them all has nothing to offer.
 */
export function pressOf(hold: Hold, tracks: readonly string[]): Press | null {
  if (!tracks.length) return null;
  if (tracks.length === 1) {
    return hold.held > 0 ? { add: false, tracks } : { add: true };
  }
  if (hold.added.length) return { add: false, tracks: hold.added };
  return hold.held >= tracks.length ? null : { add: true };
}

/**
 * The order the playlists are offered in: the last changed first, as it was
 * when the window opened, so that a playlist does not jump to the top from
 * under the pointer that has just added to it. One made since leads.
 */
export function offered<T extends { id: string; created_at: number }>(
  playlists: readonly T[],
  changedAt: ReadonlyMap<string, number>,
): T[] {
  const rank = (playlist: T) =>
    changedAt.get(playlist.id) ?? playlist.created_at;
  return [...playlists].sort(
    (one, other) =>
      Number(changedAt.has(one.id)) - Number(changedAt.has(other.id)) ||
      rank(other) - rank(one) ||
      // As the server lists those changed at once, and whatever order it
      // lists them in after one more change.
      one.id.localeCompare(other.id),
  );
}
