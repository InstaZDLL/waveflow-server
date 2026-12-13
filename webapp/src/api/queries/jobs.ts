// A library's requests, the workers that fetch them, and the catalogue an
// edition is chosen from (RFC-033).

import { infiniteQueryOptions, queryOptions } from "@tanstack/react-query";
import {
  getCatalogueRelease,
  getJobPolicies,
  type Job,
  type JobState,
  listLibraryJobs,
  listLibraryWorkers,
  searchCatalogueReleases,
} from "../index";

/**
 * How often the jobs and the workers of a library are read again while they
 * are on screen. A job moves on a worker's clock, not on the reader's: a
 * request arrives, a download advances, a publication stops, and the person
 * deciding is waiting to see it.
 */
export const JOBS_REFRESH_MS = 15_000;

export const libraryWorkersQuery = (libraryId: string) =>
  queryOptions({
    queryKey: ["library-workers", libraryId],
    queryFn: () => listLibraryWorkers(libraryId),
    refetchInterval: JOBS_REFRESH_MS,
  });

export const jobPoliciesQuery = (libraryId: string) =>
  queryOptions({
    queryKey: ["job-policies", libraryId],
    queryFn: () => getJobPolicies(libraryId),
  });

/**
 * Jobs as one answer of the server listed them, and when it arrived. The
 * same job is read by several queries a moment apart, and what one says can
 * be older than what another does.
 */
export type JobReading = { jobs: Job[]; readAt: number };

/**
 * A library's jobs, the newest first, a page at a time: the server hands a
 * cursor back until the last page. Each page is a reading of its own, since
 * an older page is asked for long after the first.
 */
export const libraryJobsQuery = (libraryId: string) =>
  infiniteQueryOptions({
    queryKey: ["library-jobs", libraryId, "all"],
    queryFn: ({ pageParam, signal }) =>
      listLibraryJobs(libraryId, { cursor: pageParam }, signal).then(
        (page) => ({ ...page, readAt: Date.now() }),
      ),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (last) => last.next_cursor ?? undefined,
    refetchInterval: JOBS_REFRESH_MS,
  });

/**
 * The library's jobs in one state, the newest hundred. Asked apart for the
 * two states somebody is waited on in, `pending` and `publishing`: a request
 * to decide or a publication that stopped must not go unseen because a
 * hundred newer jobs fill the first page of the list above. The key begins
 * as that list's does, so one invalidation reads them all again.
 */
export const libraryJobsInStateQuery = (libraryId: string, state: JobState) =>
  queryOptions({
    queryKey: ["library-jobs", libraryId, state],
    queryFn: ({ signal }) =>
      listLibraryJobs(libraryId, { state }, signal).then(
        (page): JobReading => ({ jobs: page.jobs, readAt: Date.now() }),
      ),
    refetchInterval: JOBS_REFRESH_MS,
  });

/**
 * How long what MusicBrainz answered is kept without asking again. Its
 * catalogue moves by hand, slowly, and every question takes a turn of the
 * one request a second the whole server is allowed.
 */
const CATALOGUE_FRESH_MS = 10 * 60_000;

/**
 * The editions of one release group, found by the title and artist a request
 * gave. MusicBrainz lists twenty-five at most, so a group with more does not
 * show them all.
 */
export const catalogueEditionsQuery = (
  releaseGroup: string,
  title: string,
  artist: string,
) =>
  queryOptions({
    queryKey: ["catalogue-editions", releaseGroup, title, artist],
    queryFn: ({ signal }) =>
      searchCatalogueReleases(
        { title, artist: artist || undefined, releaseGroup },
        signal,
      ),
    staleTime: CATALOGUE_FRESH_MS,
  });

/** One edition with its tracklist; asked only once one is chosen. */
export const catalogueReleaseQuery = (releaseMbid: string | null) =>
  queryOptions({
    queryKey: ["catalogue-release", releaseMbid],
    queryFn: ({ signal }) => getCatalogueRelease(releaseMbid ?? "", signal),
    enabled: releaseMbid !== null,
    staleTime: CATALOGUE_FRESH_MS,
  });
