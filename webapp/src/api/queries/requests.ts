// What a member asks a library for (RFC-033): where asking is offered, the
// records MusicBrainz knows for a search, and the member's own requests.

import {
  infiniteQueryOptions,
  keepPreviousData,
  queryOptions,
} from "@tanstack/react-query";
import {
  getRequestCapabilities,
  listMyRequests,
  type MemberRequest,
  SEARCH_MAX,
  search,
  searchCatalogueReleases,
} from "../index";
import { JOBS_REFRESH_MS } from "./jobs";

/**
 * How long the answer to "what can be asked for" is kept. A policy or a
 * grant changes by hand, rarely; whether a worker is online changes on its
 * own, and a minute is how stale the screen may say it.
 */
export const CAPABILITIES_FRESH_MS = 60_000;

/**
 * What each of the caller's libraries takes requests of. A screen that says
 * whether a worker is online reads it again on `CAPABILITIES_FRESH_MS`; the
 * rail, which only asks whether anything is offered, does not.
 */
export const requestCapabilitiesQuery = () =>
  queryOptions({
    queryKey: ["request-capabilities"],
    queryFn: ({ signal }) => getRequestCapabilities(signal),
    staleTime: CAPABILITIES_FRESH_MS,
  });

/**
 * Whether the caller has ever asked for anything: one request is read, the
 * latest. The rail keeps the way to "My requests" for somebody who has, even
 * where nothing can be asked for any more. Its key begins as the list's
 * does, so a request just made is counted.
 */
export const hasRequestsQuery = () =>
  queryOptions({
    queryKey: ["my-requests", "any"],
    queryFn: ({ signal }) =>
      listMyRequests({ limit: 1 }, signal).then(
        (page) => page.requests.length > 0,
      ),
    staleTime: CAPABILITIES_FRESH_MS,
  });

/**
 * How long what MusicBrainz answered a search is kept without asking again.
 * Every question takes a turn of the one request a second the whole server
 * is allowed, approvals included.
 */
const CATALOGUE_FRESH_MS = 10 * 60_000;

/**
 * The editions MusicBrainz lists for a title, and an artist to narrow it,
 * twenty-five at most. Fetched on a click and observed by no screen: a
 * question that is observed is read again whenever the cache is told the
 * catalogue changed, a star given to a track included, and this one is only
 * ever asked by somebody.
 */
export const catalogueRecordsQuery = (title: string, artist: string) =>
  queryOptions({
    queryKey: ["catalogue-records", title, artist],
    queryFn: ({ signal }) =>
      searchCatalogueReleases({ title, artist: artist || undefined }, signal),
    staleTime: CATALOGUE_FRESH_MS,
    // Kept as long as it is fresh: with no screen observing it, the cache
    // would drop it after its five minutes and the question be asked again.
    gcTime: CATALOGUE_FRESH_MS,
  });

/**
 * What one library holds under a needle, as many albums and tracks as the
 * server gives in one answer: asked to tell which records MusicBrainz lists
 * are the library's already, where the search page's hundred of each would
 * stop short under a common title. Its own key, since it is another answer
 * than the page's; fetched on a click and observed by no screen. Never
 * answered from the cache: a look is how the member reads the library again
 * after a record was delivered, and the half minute the other questions are
 * kept would answer that one with what was held before.
 */
export const libraryHoldingsQuery = (needle: string, libraryId: string) =>
  queryOptions({
    queryKey: ["library-holdings", needle, libraryId],
    queryFn: ({ signal }) => search(needle, libraryId, signal, SEARCH_MAX),
    staleTime: 0,
  });

/** How many older pages of the caller's requests are read in one go. */
const OLDER_REQUEST_PAGES = 20;

/** How often those older pages are read again while a screen shows them. */
const OLDER_REQUESTS_REFRESH_MS = 60_000;

/**
 * The caller's requests after `cursor`, every page of them up to twenty:
 * the ones the list above has not read. A screen that says whether a record
 * is already asked for needs them, since a request still waiting can be
 * older than a hundred that ended. Read again every minute while a screen
 * shows it, more slowly than the list above since it can be twenty pages:
 * an old request refused or delivered meanwhile is said, and a refused
 * one's record offered again. Its key begins as the list's does, so a request made or
 * withdrawn reads it again at once. A request made moves the cursor, and
 * what was read under the one before stays on screen until the reading
 * under the new one arrives; the caller tells the two apart by
 * `isPlaceholderData`.
 *
 * Past twenty pages the reading stops, and says nothing of it: a record
 * whose standing request is older than two thousand others is offered, the
 * server answers that it is already asked for, and the dialog says so. That
 * is the price of not reading a whole history at every star.
 */
export const olderRequestsQuery = (cursor: string | null) =>
  queryOptions({
    queryKey: ["my-requests", "older", cursor],
    queryFn: async ({ signal }) => {
      const requests: MemberRequest[] = [];
      let next = cursor;
      for (let page = 0; next && page < OLDER_REQUEST_PAGES; page += 1) {
        const read = await listMyRequests({ cursor: next }, signal);
        requests.push(...read.requests);
        next = read.next_cursor;
      }
      return requests;
    },
    enabled: cursor !== null,
    staleTime: JOBS_REFRESH_MS,
    refetchInterval: OLDER_REQUESTS_REFRESH_MS,
    placeholderData: keepPreviousData,
  });

/**
 * The caller's own requests, the newest first, a page at a time. Read again
 * as the jobs are: a request moves on a worker's clock, and on an approver's.
 */
export const myRequestsQuery = () =>
  infiniteQueryOptions({
    queryKey: ["my-requests"],
    queryFn: ({ pageParam, signal }) =>
      listMyRequests({ cursor: pageParam }, signal),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (last) => last.next_cursor ?? undefined,
    refetchInterval: JOBS_REFRESH_MS,
  });
