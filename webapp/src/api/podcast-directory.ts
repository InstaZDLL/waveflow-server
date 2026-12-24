import { call } from "./client";
import type { PodcastChannel } from "./podcasts";

/**
 * The podcast directory (RFC-034): the shows of the server's country, which
 * every account may browse and subscribe to. The server asks the directory;
 * the browser never does, and never learns a show's feed address.
 */
export type PodcastDirectoryStatus = {
  /** Whether podcasts are on. The other directory routes refuse while not. */
  available: boolean;
  /** The storefront every chart and search is about, two letters. */
  country: string;
  /** The genres a chart may be narrowed to, as the directory numbers them. */
  genres: number[];
};

export type PodcastDirectoryShow = {
  /** The directory's own id: what the artwork and subscription routes take. */
  id: number;
  title: string;
  author: string | null;
  genre_id: number | null;
  /** `null` when the directory did not say. */
  episode_count: number | null;
  explicit: boolean | null;
  /** Whether the artwork route has a picture to try. */
  has_artwork: boolean;
  /** The channel, when the server already follows this show. */
  channel_id: string | null;
};

export type PodcastDirectoryListing = { shows: PodcastDirectoryShow[] };

export const getPodcastDirectoryStatus = () =>
  call<PodcastDirectoryStatus>("/api/v2/podcasts/directory");

export const searchPodcastDirectory = (term: string) =>
  call<PodcastDirectoryListing>(
    `/api/v2/podcasts/directory/search?term=${encodeURIComponent(term)}`,
  );

/** The country's chart, or the chart of one of the directory's genres. */
export const getPodcastDirectoryChart = (genre: number | null) =>
  call<PodcastDirectoryListing>(
    genre === null
      ? "/api/v2/podcasts/directory/chart"
      : `/api/v2/podcasts/directory/chart?genre=${genre}`,
  );

/**
 * Subscribes the server to a show, for every account. Answers the channel,
 * which is the one already there when the show was followed.
 */
export const subscribeDirectoryShow = (id: number) =>
  call<PodcastChannel>(`/api/v2/podcasts/directory/shows/${id}/subscription`, {
    method: "POST",
  });

/**
 * What `Artwork` is handed for a directory show's picture: a name of this
 * client's own, which `artworkUrl` reads as the show's artwork route. A
 * show has no content hash until it is subscribed.
 */
const SHOW_ARTWORK = "podcast-show:";

export const podcastShowArtworkId = (id: number) => `${SHOW_ARTWORK}${id}`;

/** The directory show an artwork id names, or `null` for a content hash. */
export function podcastShowOfArtworkId(id: string): string | null {
  return id.startsWith(SHOW_ARTWORK) ? id.slice(SHOW_ARTWORK.length) : null;
}
