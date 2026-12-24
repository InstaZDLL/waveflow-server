// The directory listings this client holds, and what a channel's change
// writes into them (RFC-034).

import type { QueryClient } from "@tanstack/react-query";

import type { PodcastDirectoryListing } from "../api";
import { PODCAST_DIRECTORY_LISTINGS } from "../api/queries";

const LISTINGS = { queryKey: PODCAST_DIRECTORY_LISTINGS };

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
  rewrite(client, (show) =>
    show.id === showId ? { ...show, channel_id: channelId } : show,
  );
}

/**
 * Takes a removed channel out of every listing held, at once, and marks
 * them to be read again: until they are, none offers to open it.
 */
export function forgetChannel(client: QueryClient, channelId: string): void {
  rewrite(client, (show) =>
    show.channel_id === channelId ? { ...show, channel_id: null } : show,
  );
  void client.invalidateQueries(LISTINGS);
}
