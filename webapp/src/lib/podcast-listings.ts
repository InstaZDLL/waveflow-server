// The directory listings this client holds, and what a channel's change
// writes into them (RFC-034).

import type { QueryClient } from "@tanstack/react-query";

import type { PodcastDirectoryListing } from "../api";
import { PODCAST_DIRECTORY_LISTINGS } from "../api/queries";

const LISTINGS = { queryKey: PODCAST_DIRECTORY_LISTINGS };

/**
 * The channels each client was told are gone. A channel's id is drawn once
 * and never given again, so one named here stays gone: a listing that
 * arrives late is not marked with it.
 */
const removed = new WeakMap<QueryClient, Set<string>>();

/** Writes into every listing held, leaving as stale the ones that were. */
function rewrite(
  client: QueryClient,
  change: (
    show: PodcastDirectoryListing["shows"][number],
  ) => PodcastDirectoryListing["shows"][number],
): void {
  // A write makes a listing fresh again, and one a removal had marked to be
  // read again would then be held as it is for its whole while.
  const stale = new Set(
    client
      .getQueryCache()
      .findAll(LISTINGS)
      .filter((query) => query.state.isInvalidated)
      .map((query) => query.queryHash),
  );
  client.setQueriesData<PodcastDirectoryListing>(
    LISTINGS,
    (known) => known && { shows: known.shows.map(change) },
  );
  void client.invalidateQueries({
    ...LISTINGS,
    refetchType: "none",
    predicate: (query) => stale.has(query.queryHash),
  });
}

/**
 * Marks a show followed in every listing held, the one shown and the ones
 * come back to, without asking the directory again for questions the account
 * is counted for.
 *
 * A listing being read is given up first: its answer was asked before the
 * subscription, and would put *Subscribe* back over what is written here.
 */
export async function markShowFollowed(
  client: QueryClient,
  showId: number,
  channelId: string,
): Promise<void> {
  // Only one that holds a listing already: given up, it goes back to what
  // it held. One read for the first time would go back to nothing, and stay
  // there with nobody to ask for it again.
  await client.cancelQueries({
    ...LISTINGS,
    predicate: (query) => query.state.data !== undefined,
  });
  const followed = (show: PodcastDirectoryListing["shows"][number]) =>
    show.id === showId ? { ...show, channel_id: channelId } : show;
  // A listing read for the first time was asked before the subscription
  // too, and may answer without it: it is left to arrive, and marked then.
  const cache = client.getQueryCache();
  const arriving = new Set(
    cache
      .findAll({
        ...LISTINGS,
        predicate: (query) =>
          query.state.data === undefined &&
          query.state.fetchStatus === "fetching",
      })
      .map((query) => query.queryHash),
  );
  if (arriving.size) {
    const stop = cache.subscribe((event) => {
      if (!arriving.has(event.query.queryHash)) return;
      const settled =
        event.type === "removed" ||
        (event.type === "updated" &&
          (event.action.type === "success" || event.action.type === "error"));
      if (!settled) return;
      arriving.delete(event.query.queryHash);
      if (!arriving.size) stop();
      if (event.type === "updated" && event.action.type === "success") {
        const { queryKey } = event.query;
        // Once the cache has finished telling of this answer, and unless
        // the channel was removed while it was on its way.
        queueMicrotask(() => {
          if (removed.get(client)?.has(channelId)) return;
          client.setQueryData<PodcastDirectoryListing>(
            queryKey,
            (known) => known && { shows: known.shows.map(followed) },
          );
        });
      }
    });
  }
  rewrite(client, followed);
}

/**
 * Takes a removed channel out of every listing held, at once, and marks
 * them to be read again: until they are, none offers to open it.
 */
export function forgetChannel(client: QueryClient, channelId: string): void {
  const gone = removed.get(client) ?? new Set<string>();
  removed.set(client, gone.add(channelId));
  rewrite(client, (show) =>
    show.channel_id === channelId ? { ...show, channel_id: null } : show,
  );
  void client.invalidateQueries(LISTINGS);
}
