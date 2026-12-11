import { call } from "./client";

/**
 * An internet radio station the account keeps.
 *
 * Not a {@link Song}: no library, no duration, nothing scanned. The server
 * stores the address and hands it over without ever fetching it, so the
 * browser is what connects — which is also why a station that will not play
 * fails in the player and not in a server response.
 *
 * Its image is the exception: the server fetches it once, when it is set, into
 * the artwork store, and hands out `artwork_hash`. The browser never loads the
 * image from the station's host (RFC-019's `img-src`), so `image_url` is only
 * what the form shows back.
 */
export type RadioStation = {
  id: string;
  name: string;
  stream_url: string;
  homepage_url: string | null;
  /** The image address the account gave, kept even when it could not be fetched. */
  image_url: string | null;
  /** The fetched image; `null` when there is none, or its fetch failed. */
  artwork_hash: string | null;
  created_at: number;
  updated_at: number;
};

/** What a station is created or replaced with. */
export type RadioStationDraft = {
  name: string;
  stream_url: string;
  homepage_url?: string | null;
  /**
   * Absent, the stored image stays; `null`, it is cleared. The one field a
   * replacement does not clear by omission, so a client that never heard of
   * it — a Subsonic one above all — cannot take a station's image away.
   */
  image_url?: string | null;
};

export const listRadioStations = () =>
  call<RadioStation[]>("/api/v2/radio-stations");

export const createRadioStation = (draft: RadioStationDraft) =>
  call<RadioStation>("/api/v2/radio-stations", {
    method: "POST",
    body: JSON.stringify(draft),
  });

/**
 * A replacement and not a patch: the body carries every field, so leaving the
 * homepage out clears it. The route is a `PUT` because the Subsonic
 * `updateInternetRadioStation` it shares a service with behaves that way, and
 * two doors onto one list must not disagree about what an absent field means.
 */
export const replaceRadioStation = (id: string, draft: RadioStationDraft) =>
  call<RadioStation>(`/api/v2/radio-stations/${id}`, {
    method: "PUT",
    body: JSON.stringify(draft),
  });

export const deleteRadioStation = (id: string) =>
  call<void>(`/api/v2/radio-stations/${id}`, { method: "DELETE" });

/**
 * Whether the radio-browser.info directory can be browsed on this server
 * (`WAVEFLOW_RADIO_DIRECTORY`, off by default). Asks nothing of the directory.
 */
export type RadioDirectoryStatus = { enabled: boolean };

/**
 * A station found in the directory, not yet in any list.
 *
 * The server asked for it, not the browser, and listed it only if a station
 * could be saved with its name and its address. Its image is not fetched
 * while browsing; adding the station fetches it once, as a typed one's is.
 */
export type DirectoryStation = {
  /** The directory's own id, which adding the station names. */
  id: string;
  name: string;
  stream_url: string;
  homepage_url: string | null;
  image_url: string | null;
  /** ISO 3166-1 alpha-2, upper case. */
  country_code: string | null;
  tags: string[];
  codec: string | null;
  bitrate: number | null;
  /** HLS: not every browser plays it natively. */
  hls: boolean;
};

export type DirectoryStationPage = {
  stations: DirectoryStation[];
  /** Whether the next offset may list more. */
  has_more: boolean;
};

export type DirectoryTag = { name: string; station_count: number };

export type DirectoryCountry = {
  code: string;
  name: string;
  station_count: number;
};

export type DirectoryFilter = {
  order: "popular" | "trending";
  tag?: string;
  country?: string;
  q?: string;
};

/** How many stations one page of the directory holds. */
export const DIRECTORY_PAGE_SIZE = 50;

export const getRadioDirectoryStatus = () =>
  call<RadioDirectoryStatus>("/api/v2/radio/directory");

export const listDirectoryStations = (
  filter: DirectoryFilter,
  offset: number,
) => {
  const query = new URLSearchParams({ order: filter.order });
  if (filter.tag) query.set("tag", filter.tag);
  if (filter.country) query.set("country", filter.country);
  if (filter.q) query.set("q", filter.q);
  if (offset) query.set("offset", String(offset));
  return call<DirectoryStationPage>(
    `/api/v2/radio/directory/stations?${query.toString()}`,
  );
};

export const listDirectoryTags = () =>
  call<DirectoryTag[]>("/api/v2/radio/directory/tags");

export const listDirectoryCountries = () =>
  call<DirectoryCountry[]>("/api/v2/radio/directory/countries");

/** Adds the directory's station to this account's list, as a typed one. */
/**
 * Adds a directory station with the address it was shown with. The server
 * adds that address or nothing: 412 when the directory now gives another, so
 * the list is shown again rather than a station saved unchecked.
 */
export const addDirectoryStation = (directoryId: string, streamUrl: string) =>
  call<RadioStation>(`/api/v2/radio/directory/stations/${directoryId}`, {
    method: "POST",
    body: JSON.stringify({ stream_url: streamUrl }),
  });
