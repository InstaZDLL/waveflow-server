// What an account keeps: playlists, shares, bookmarks, radio, podcasts.

import { queryOptions } from "@tanstack/react-query";
import {
  getPlaylist,
  getPodcastChannel,
  getPodcastDirectoryChart,
  getPodcastDirectoryStatus,
  getPodcastOverview,
  getRadioDirectoryStatus,
  getSmartPlaylist,
  listBookmarks,
  listDirectoryCountries,
  listDirectoryTags,
  listPlaylistSummaries,
  listRadioStations,
  listShares,
  listSmartPlaylists,
  searchPodcastDirectory,
} from "../index";

/**
 * This account's playlists and the public ones of others, counted but not
 * loaded: what the list of playlists and the playlist picker show.
 */
export const playlistsQuery = () =>
  queryOptions({ queryKey: ["playlists"], queryFn: listPlaylistSummaries });

/**
 * One playlist with its tracks, opened from the list. Under the listing's key,
 * so that everything invalidating the listing reads the open one again too.
 */
export const playlistQuery = (id: string) =>
  queryOptions({
    queryKey: ["playlists", id],
    queryFn: () => getPlaylist(id),
  });

export const sharesQuery = () =>
  queryOptions({ queryKey: ["shares"], queryFn: listShares });

export const bookmarksQuery = () =>
  queryOptions({ queryKey: ["bookmarks"], queryFn: listBookmarks });

export const radioStationsQuery = () =>
  queryOptions({ queryKey: ["radio-stations"], queryFn: listRadioStations });

/** Whether the podcast directory is on, and its country: read once a session. */
export const podcastDirectoryStatusQuery = () =>
  queryOptions({
    queryKey: ["podcast-directory", "status"],
    queryFn: getPodcastDirectoryStatus,
    staleTime: Number.POSITIVE_INFINITY,
  });

/**
 * What the directory lists: a search when there is a term, else the chart of
 * the genre, or of the country. The server keeps its answers for a while, and
 * each question is counted against the account, so one is not asked again
 * for coming back to it.
 */
/** Every listing held, whatever it asked: what a channel's change reaches. */
export const PODCAST_DIRECTORY_LISTINGS = ["podcast-directory", "listing"];

export const podcastDirectoryListingQuery = (
  term: string,
  genre: number | null,
) =>
  queryOptions({
    queryKey: [...PODCAST_DIRECTORY_LISTINGS, term, term ? null : genre],
    queryFn: () =>
      term ? searchPodcastDirectory(term) : getPodcastDirectoryChart(genre),
    staleTime: 5 * 60 * 1000,
    retry: false,
  });

/** Whether the radio directory is on: a setting, so read once a session. */
export const radioDirectoryStatusQuery = () =>
  queryOptions({
    queryKey: ["radio-directory", "status"],
    queryFn: getRadioDirectoryStatus,
    staleTime: Number.POSITIVE_INFINITY,
  });

/**
 * The directory's tags and countries. The server keeps them for a while, so
 * a page opened again asks the directory nothing; here they are held for the
 * session.
 */
export const radioDirectoryTagsQuery = () =>
  queryOptions({
    queryKey: ["radio-directory", "tags"],
    queryFn: listDirectoryTags,
    staleTime: Number.POSITIVE_INFINITY,
  });

export const radioDirectoryCountriesQuery = () =>
  queryOptions({
    queryKey: ["radio-directory", "countries"],
    queryFn: listDirectoryCountries,
    staleTime: Number.POSITIVE_INFINITY,
  });

/**
 * Smart playlists (RFC-025), counted but not loaded: a listing carries what
 * each one answers now, and the tracks are asked for when one is opened.
 */
export const smartPlaylistsQuery = () =>
  queryOptions({ queryKey: ["smart-playlists"], queryFn: listSmartPlaylists });

/** One smart playlist, evaluated by the server at the moment it is asked. */
export const smartPlaylistQuery = (id: string) =>
  queryOptions({
    queryKey: ["smart-playlists", id],
    queryFn: () => getSmartPlaylist(id),
  });

/** The podcasts page: the switch, this account's role, the channels. */
export const podcastsQuery = () =>
  queryOptions({ queryKey: ["podcasts"], queryFn: getPodcastOverview });

/** One channel and its episodes, with this account's position in each. */
export const podcastChannelQuery = (id: string) =>
  queryOptions({
    queryKey: ["podcasts", id],
    queryFn: () => getPodcastChannel(id),
  });
