// Library upkeep: needs attention, quality, filed folders, missing files.

import { infiniteQueryOptions, queryOptions } from "@tanstack/react-query";
import {
  ATTENTION_TRACKS_PAGE,
  DUPLICATES_PAGE,
  ENRICHMENT_PAGE,
  type EnrichmentArtistState,
  type EnrichmentState,
  FOLDER_TRACKS_PAGE,
  getAttentionSummary,
  getEnrichmentStatus,
  getQualitySummary,
  getTrackQuality,
  listAttentionTracks,
  listCreditCandidates,
  listCreditDecisions,
  listDuplicates,
  listEnrichmentAlbums,
  listEnrichmentArtists,
  listFolders,
  listFolderTracks,
  listPurgedTracks,
  listQualityTracks,
  listUnavailableTracks,
  QUALITY_TRACKS_PAGE,
  type QualityVerdict,
  type TrackCategory,
  UNAVAILABLE_PAGE,
} from "../index";

/**
 * "Needs attention" (RFC-015): every query of the page is keyed under
 * `attention` and the library, so one invalidation after a decision, a
 * correction or a scan refreshes the whole page.
 */
export const attentionSummaryQuery = (libraryId: string) =>
  queryOptions({
    queryKey: ["attention", libraryId, "summary"],
    queryFn: () => getAttentionSummary(libraryId),
  });

export const creditCandidatesQuery = (libraryId: string) =>
  queryOptions({
    queryKey: ["attention", libraryId, "credits"],
    queryFn: () => listCreditCandidates(libraryId),
  });

export const creditDecisionsQuery = (libraryId: string) =>
  queryOptions({
    queryKey: ["attention", libraryId, "decisions"],
    queryFn: () => listCreditDecisions(libraryId),
  });

/** The tracks of one category, a page at a time. A short page is the end. */
export const attentionTracksQuery = (
  libraryId: string,
  category: TrackCategory,
) =>
  infiniteQueryOptions({
    queryKey: ["attention", libraryId, "tracks", category],
    queryFn: ({ pageParam, signal }) =>
      listAttentionTracks(
        libraryId,
        category,
        pageParam,
        ATTENTION_TRACKS_PAGE,
        signal,
      ),
    initialPageParam: 0,
    getNextPageParam: (last, _pages, lastParam) =>
      last.length < ATTENTION_TRACKS_PAGE
        ? undefined
        : lastParam + ATTENTION_TRACKS_PAGE,
  });

/**
 * The MusicBrainz page (RFC-032): keyed under `enrichment` and the library, so
 * one invalidation after a decision refreshes the counts and every list.
 */
export const enrichmentStatusQuery = (libraryId: string) =>
  queryOptions({
    queryKey: ["enrichment", libraryId, "status"],
    queryFn: () => getEnrichmentStatus(libraryId),
  });

/** The albums in one state, a page at a time. A short page is the end. */
export const enrichmentAlbumsQuery = (
  libraryId: string,
  state: EnrichmentState,
) =>
  infiniteQueryOptions({
    queryKey: ["enrichment", libraryId, "albums", state],
    queryFn: ({ pageParam, signal }) =>
      listEnrichmentAlbums(libraryId, state, pageParam, signal),
    initialPageParam: 0,
    getNextPageParam: (last, _pages, lastParam) =>
      last.length < ENRICHMENT_PAGE ? undefined : lastParam + ENRICHMENT_PAGE,
  });

/** The artists in one state, a page at a time, as the albums are. */
export const enrichmentArtistsQuery = (
  libraryId: string,
  state: EnrichmentArtistState,
) =>
  infiniteQueryOptions({
    queryKey: ["enrichment", libraryId, "artists", state],
    queryFn: ({ pageParam, signal }) =>
      listEnrichmentArtists(
        libraryId,
        state,
        pageParam,
        ENRICHMENT_PAGE,
        signal,
      ),
    initialPageParam: 0,
    getNextPageParam: (last, _pages, lastParam) =>
      last.length < ENRICHMENT_PAGE ? undefined : lastParam + ENRICHMENT_PAGE,
  });

/**
 * The quality page (RFC-016): keyed under `quality` and the library, so one
 * invalidation after a request for a new analysis refreshes the whole page.
 * While the analysis runs, the summary is asked again every ten seconds by the
 * page itself; the list follows when the counts move.
 */
export const qualitySummaryQuery = (libraryId: string) =>
  queryOptions({
    queryKey: ["quality", libraryId, "summary"],
    queryFn: () => getQualitySummary(libraryId),
  });

/** One filter of the list, a page at a time. A short page is the end. */
export const qualityTracksQuery = (
  libraryId: string,
  filter: { verdict?: QualityVerdict; codec?: string },
) =>
  infiniteQueryOptions({
    queryKey: [
      "quality",
      libraryId,
      "tracks",
      filter.verdict ?? "",
      filter.codec ?? "",
    ],
    queryFn: ({ pageParam, signal }) =>
      listQualityTracks(
        libraryId,
        filter,
        pageParam,
        QUALITY_TRACKS_PAGE,
        signal,
      ),
    initialPageParam: 0,
    getNextPageParam: (last, _pages, lastParam) =>
      last.length < QUALITY_TRACKS_PAGE
        ? undefined
        : lastParam + QUALITY_TRACKS_PAGE,
  });

/** One track's verdict and spectrum, for its properties. */
export const trackQualityQuery = (trackId: string) =>
  queryOptions({
    queryKey: ["track-quality", trackId],
    queryFn: () => getTrackQuality(trackId),
  });

/**
 * A library's whole filed tree: bounded by the server's folder cap, so it
 * is held whole rather than paged.
 */
export const filedTreeQuery = (libraryId: string) =>
  queryOptions({
    queryKey: ["filed-tree", libraryId],
    queryFn: () => listFolders(libraryId),
  });

/**
 * The tracks filed in one folder, or the unfiled ones, a page at a time. A
 * short page is the end.
 */
export const folderTracksQuery = (libraryId: string, folder: string) =>
  infiniteQueryOptions({
    queryKey: ["folder-tracks", libraryId, folder],
    queryFn: ({ pageParam, signal }) =>
      listFolderTracks(
        libraryId,
        folder,
        pageParam,
        FOLDER_TRACKS_PAGE,
        signal,
      ),
    initialPageParam: 0,
    getNextPageParam: (last, _pages, lastParam) =>
      last.length < FOLDER_TRACKS_PAGE
        ? undefined
        : lastParam + FOLDER_TRACKS_PAGE,
  });

/**
 * The files a library's scans can no longer find (RFC-021), a page at a time,
 * oldest first. Keyed under `missing` and the library, so one invalidation
 * after a purge refreshes the page.
 */
export const unavailableTracksQuery = (libraryId: string) =>
  infiniteQueryOptions({
    queryKey: ["missing", libraryId],
    queryFn: ({ pageParam, signal }) =>
      listUnavailableTracks(libraryId, pageParam, UNAVAILABLE_PAGE, signal),
    initialPageParam: 0,
    getNextPageParam: (last, _pages, lastParam) =>
      last.tracks.length < UNAVAILABLE_PAGE
        ? undefined
        : lastParam + UNAVAILABLE_PAGE,
  });

export const purgedTracksQuery = (libraryId: string) =>
  infiniteQueryOptions({
    queryKey: ["missing", libraryId, "purged"],
    queryFn: ({ pageParam, signal }) =>
      listPurgedTracks(libraryId, pageParam, UNAVAILABLE_PAGE, signal),
    initialPageParam: 0,
    getNextPageParam: (last, _pages, lastParam) =>
      last.tracks.length < UNAVAILABLE_PAGE
        ? undefined
        : lastParam + UNAVAILABLE_PAGE,
  });

/**
 * A library's duplicates (RFC-036 decision 8), a page of groups at a time.
 * Keyed under `duplicates` and the library, so one invalidation after a pin
 * or a deletion refreshes the page.
 */
export const duplicatesQuery = (libraryId: string) =>
  infiniteQueryOptions({
    queryKey: ["duplicates", libraryId],
    queryFn: ({ pageParam, signal }) =>
      listDuplicates(libraryId, pageParam, DUPLICATES_PAGE, signal),
    initialPageParam: 0,
    // By the total, which the server counts over the whole library: a page
    // that happens to be full is not a promise of another.
    getNextPageParam: (last, _pages, lastParam) =>
      last.groups.length === 0 || lastParam + last.groups.length >= last.total
        ? undefined
        : lastParam + DUPLICATES_PAGE,
  });
