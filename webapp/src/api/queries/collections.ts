// What an account keeps: playlists, shares, bookmarks, radio, podcasts.

import { queryOptions } from "@tanstack/react-query";
import {
  getPlaylist,
  getPodcastChannel,
  getPodcastOverview,
  getSmartPlaylist,
  listBookmarks,
  listPlaylistSummaries,
  listRadioStations,
  listShares,
  listSmartPlaylists,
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
