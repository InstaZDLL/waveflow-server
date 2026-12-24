// The directory listings this client holds, and what a channel's change
// writes into them (RFC-034).

import type { QueryClient } from "@tanstack/react-query";

import {
  channelWasRemoved,
  noteChannelRemoved,
  type PodcastDirectoryListing,
} from "../api";
import { PODCAST_DIRECTORY_LISTINGS } from "../api/queries";

const LISTINGS = { queryKey: PODCAST_DIRECTORY_LISTINGS };

type Show = PodcastDirectoryListing["shows"][number];

/** Writes into every listing held, leaving as stale the ones that were. */
function rewrite(client: QueryClient, change: (show: Show) => Show): void {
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
 * A listing being read was asked before the subscription, and may answer
 * without it. It is left to arrive — it may bring other news, and one read
 * for the first time has nothing to go back to — and is marked then, unless
 * the channel was removed meanwhile.
 */
export function markShowFollowed(
  client: QueryClient,
  showId: number,
  channelId: string,
): void {
  const followed = (show: Show) =>
    show.id === showId ? { ...show, channel_id: channelId } : show;
  const cache = client.getQueryCache();
  const arriving = new Set(
    cache
      .findAll({
        ...LISTINGS,
        predicate: (query) => query.state.fetchStatus === "fetching",
      })
      .map((query) => query.queryHash),
  );
  if (arriving.size) {
    const stop = cache.subscribe((event) => {
      if (!arriving.has(event.query.queryHash)) return;
      // A read given up answers nothing: it goes back to what it held, and
      // is no longer being read.
      const settled =
        event.type === "removed" ||
        (event.type === "updated" &&
          (event.action.type === "success" ||
            event.action.type === "error" ||
            event.query.state.fetchStatus === "idle"));
      if (!settled) return;
      // A write of this client's own into a listing still being read is not
      // its answer.
      if (
        event.type === "updated" &&
        event.action.type === "success" &&
        event.action.manual
      ) {
        return;
      }
      arriving.delete(event.query.queryHash);
      if (!arriving.size) stop();
      if (event.type === "updated" && event.action.type === "success") {
        const { queryKey } = event.query;
        // Once the cache has finished telling of this answer.
        queueMicrotask(() => {
          if (channelWasRemoved(channelId)) return;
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
 * them to be read again: until they are, none offers to open it. A listing
 * that was asked before the removal and answers after it is read without the
 * channel too, by `noteChannelRemoved`.
 */
export function forgetChannel(client: QueryClient, channelId: string): void {
  noteChannelRemoved(channelId);
  rewrite(client, (show) =>
    show.channel_id === channelId ? { ...show, channel_id: null } : show,
  );
  void client.invalidateQueries(LISTINGS);
}
