import type { Song } from "./catalog";
import { call } from "./client";
import type { TrackQuality } from "./quality";

/**
 * One version of a track (RFC-036 decision 6): the same recording in another
 * file. `version_of` is `null` on the one that stands for the group, which is
 * the one every browsed listing shows.
 */
export type TrackVersion = Song & {
  /** Relative to the library root, with `/` separators. */
  relative_path: string;
  quality: TrackQuality;
  /** Sent by a client or delivered by a worker, rather than filed on disk. */
  received: boolean;
  /** Whether a manager pinned this version to stand for its group. */
  pinned: boolean;
};

/** One group of a library's duplicates: a track and its other versions. */
export type DuplicateGroup = {
  /** Two of the versions are the same bytes at two paths. */
  exact: boolean;
  /** The version that stands for the group first. */
  versions: TrackVersion[];
};

export type DuplicateGroups = {
  /** How many groups the library holds, whatever the page. */
  total: number;
  groups: DuplicateGroup[];
};

/**
 * What deleting a received file would take, and what stands in its way as
 * things are (RFC-036 decision 8). The counts are over every account.
 * Nothing here is a promise: the deletion sweeps expired uploads first.
 */
export type ReceivedFileRemoval = {
  favorites: number;
  ratings: number;
  playlist_entries: number;
  /** The track has no other available version: the deletion is refused. */
  last_version: boolean;
  /** Uploads of the same bytes that have not expired. Each refuses it. */
  upload_sessions: number;
  /** Those that have expired, which the deletion sweeps first. */
  expired_upload_sessions: number;
  /** A worker's publication names the track or its path. */
  publishing: boolean;
};

/** What deleting a received file took. */
export type ReceivedFileRemoved = {
  favorites: number;
  ratings: number;
  playlist_entries: number;
  /** Whether the file has left the disk. */
  file_removed: boolean;
  /**
   * Whether the server will try the file again. Both false: it will not,
   * and where the file is is not known. Either it is no longer one the
   * server may remove (a link, other bytes, a library moved meanwhile) and
   * it stays, or it was removed and the disk did not say so in time.
   */
  removal_pending: boolean;
};

/** How many groups one page of the duplicates carries. */
export const DUPLICATES_PAGE = 50;

export const getTrackVersions = (trackId: string, signal?: AbortSignal) =>
  call<TrackVersion[]>(`/api/v2/tracks/${trackId}/versions`, { signal });

/** A library's duplicates. Owners and managers; anyone else gets a `404`. */
export const listDuplicates = (
  libraryId: string,
  offset: number,
  limit = DUPLICATES_PAGE,
  signal?: AbortSignal,
) =>
  call<DuplicateGroups>(
    `/api/v2/libraries/${libraryId}/duplicates?${new URLSearchParams({
      offset: String(offset),
      limit: String(limit),
    })}`,
    { signal },
  );

/** Pins this version: it stands for its group before every other rule. */
export const pinTrackVersion = (trackId: string) =>
  call<TrackVersion[]>(`/api/v2/tracks/${trackId}/preferred`, {
    method: "PUT",
  });

/** Takes the pin off: the rules choose again. */
export const unpinTrackVersion = (trackId: string) =>
  call<TrackVersion[]>(`/api/v2/tracks/${trackId}/preferred`, {
    method: "DELETE",
  });

export const getReceivedFileRemoval = (trackId: string) =>
  call<ReceivedFileRemoval>(`/api/v2/tracks/${trackId}/file/removal`);

/**
 * Deletes a file the server received, and its track with it. Not undone.
 * `409` for the last version, a library being scanned, or an upload or a
 * publication on the same bytes; `503` when the disk did not answer.
 */
export const deleteReceivedFile = (trackId: string) =>
  call<ReceivedFileRemoved>(`/api/v2/tracks/${trackId}/file`, {
    method: "DELETE",
  });
