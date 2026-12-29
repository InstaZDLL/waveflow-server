import { call } from "./client";

/**
 * Podcasts (RFC-025): one list per server, which every account listens to.
 * Episodes are downloaded by the server when an account asks (RFC-035), then played
 * from it like a track — `streamUrl(episode.id)` — and the position is kept
 * with `setBookmark(episode.id, …)`, as a track's is.
 */
export type PodcastChannel = {
  id: string;
  /**
   * The feed address, to an account that may manage podcasts; `null` to
   * everyone else, because a private feed carries its token in its path as
   * often as in its query.
   */
  url: string | null;
  title: string;
  description: string | null;
  site_url: string | null;
  /**
   * The cover address the feed names, to an account that may manage
   * podcasts; `null` to everyone else, like `url`. Never loaded by the
   * browser: the server fetches the cover and hands out `artwork_hash`.
   */
  image_url: string | null;
  /** The cover, in the artwork store; `null` until a fetch succeeds. */
  artwork_hash: string | null;
  status: "completed" | "error";
  /** Why the last fetch failed, as a word: `unreached`, `http_404`, `invalid_feed`… */
  error: string | null;
  created_at: number;
  refreshed_at: number | null;
  episode_count: number;
  /** On a read of one channel. */
  episodes?: PodcastEpisode[];
};

export type PodcastEpisodeStatus =
  | "new"
  | "downloading"
  | "completed"
  | "error"
  | "deleted";

export type PodcastEpisode = {
  id: string;
  channel_id: string;
  channel_title: string;
  /** The channel's cover: an episode shows its channel's. */
  artwork_hash: string | null;
  title: string;
  description: string | null;
  published_at: number | null;
  duration_ms: number | null;
  status: PodcastEpisodeStatus;
  error: string | null;
  size: number | null;
  suffix: string | null;
  content_type: string | null;
  /** Where this account stopped, from its bookmark. */
  position_ms: number | null;
  created_at: number;
  /** Whether this account asked for the copy the server holds or is fetching. */
  requested_by_me: boolean;
  /**
   * Whether this account may ask for the episode to be downloaded, and
   * whether it may give the copy back (RFC-035). The server works both out,
   * from the account, the episode and the channel: the page shows a button
   * for each and decides neither.
   */
  can_download: boolean;
  can_remove_download: boolean;
  /**
   * What has arrived of the file while this episode is the one being
   * downloaded, in bytes, and how large its host said it is. One download
   * runs at a time: a `downloading` episode with neither has, as a rule, not
   * had its turn, and one with no total comes from a host that did not say.
   */
  downloaded_bytes?: number;
  download_total_bytes?: number;
};

/** What this account may have downloaded (RFC-035). */
export type PodcastDownloads = {
  /** Whether this account may ask for a download at all. */
  allowed: boolean;
  /**
   * What the episodes this account asked for occupy, and the most they may.
   * Absent for an account that manages podcasts, which no share holds.
   */
  used_bytes?: number;
  limit_bytes?: number;
};

export type PodcastOverview = {
  /** `WAVEFLOW_PODCASTS`: off by default. */
  enabled: boolean;
  /** Whether this account may subscribe by a feed address, refresh and delete. */
  can_manage: boolean;
  downloads: PodcastDownloads;
  channels: PodcastChannel[];
};

export const getPodcastOverview = () =>
  call<PodcastOverview>("/api/v2/podcasts");

export const getPodcastChannel = (id: string) =>
  call<PodcastChannel>(`/api/v2/podcasts/${id}`);

/** The feed is fetched and read before anything is stored. */
export const subscribePodcast = (url: string) =>
  call<PodcastChannel>("/api/v2/podcasts", {
    method: "POST",
    body: JSON.stringify({ url }),
  });

export const unsubscribePodcast = (id: string) =>
  call<void>(`/api/v2/podcasts/${id}`, { method: "DELETE" });

export const refreshPodcasts = () =>
  call<void>("/api/v2/podcasts/refresh", { method: "POST" });

export const downloadPodcastEpisode = (id: string) =>
  call<void>(`/api/v2/podcast-episodes/${id}/download`, { method: "POST" });

/** Gives the copy back: the episode stays in the list, to be asked for again. */
export const removePodcastDownload = (id: string) =>
  call<void>(`/api/v2/podcast-episodes/${id}/download`, { method: "DELETE" });

export const deletePodcastEpisode = (id: string) =>
  call<void>(`/api/v2/podcast-episodes/${id}`, { method: "DELETE" });
