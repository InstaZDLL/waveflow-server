// What a member asks a library for (RFC-033): where asking is offered, the
// records MusicBrainz knows for a search, and the member's own requests.

import { infiniteQueryOptions, queryOptions } from "@tanstack/react-query";
import {
  getRequestCapabilities,
  listMyRequests,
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
