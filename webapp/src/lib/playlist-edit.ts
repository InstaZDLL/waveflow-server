import type { QueryClient } from "@tanstack/react-query";

/**
 * Shows the playlist an edit answered, where it is still an answer anybody
 * is waiting for.
 *
 * An edit is a round trip, and the page may have moved on by the time it
 * answers. Signed out and in again as someone else, the cache is the next
 * account's: the answer is the previous account's view of the playlist, its
 * tracks read through that account's libraries, and written there it would
 * be shown to the wrong person. Deleted meanwhile, the playlist's place in
 * the cache is gone on purpose, and writing it back would draw a playlist
 * that no longer exists, with every control.
 *
 * So the answer is kept only for the session that asked, and only while the
 * cache still holds what it would replace. Answers whether it was kept.
 */
export function keepEdited<Answer>(
  client: QueryClient,
  key: readonly unknown[],
  answer: Answer,
  /** Whether the session that sent the edit is still the one signed in. */
  sameSession: boolean,
): boolean {
  if (!sameSession || client.getQueryData(key) === undefined) return false;
  client.setQueryData(key, answer);
  return true;
}
