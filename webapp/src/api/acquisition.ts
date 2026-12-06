// The acquisition sidecar, as the web client sees it (WaveFlow Acquisition).
//
// Search and covers are public to signed-in viewers; requesting and the admin
// dashboard carry the WaveFlow session bearer, which the sidecar verifies
// against the library server to learn whether the caller is an administrator.
//
// Authenticated calls go through `request`, not a bare `fetch`: it attaches
// the bearer, renews an expired access token once and retries. A poll that
// meets an expired token therefore refreshes instead of blanking the screen.

import { serverUrl } from "./base";
import { ApiError, request } from "./client";

/** One MusicBrainz release group, as the sidecar presents it. */
export type AcquisitionResult = {
  mbid: string;
  title: string;
  artist: string;
  year: number | null;
  /** "Album", "EP", "Album · Live", … */
  kind: string | null;
};

/** The front cover, proxied by the sidecar so the browser stays on our origin. */
export function acquisitionCoverUrl(mbid: string): string {
  return serverUrl(`/acquire/cover?mbid=${encodeURIComponent(mbid)}`);
}

/**
 * Ask MusicBrainz (through the sidecar) for release groups matching `query`.
 * The sidecar requires the signed-in account on the public proxy, so this goes
 * through `request` like every other authenticated call.
 */
export async function searchAcquisition(
  query: string,
  signal?: AbortSignal,
): Promise<AcquisitionResult[]> {
  try {
    const res = await request(
      `/acquire/search?q=${encodeURIComponent(query)}`,
      { signal },
    );
    if (!res.ok) return [];
    return (await res.json()) as AcquisitionResult[];
  } catch {
    return [];
  }
}

/**
 * Request a release. An administrator acquires at once ("acquired" /
 * "notfound"); anyone else is queued for approval ("pending").
 */
export type RequestStatus =
  | "acquired"
  | "acquiring"
  | "approved"
  | "pending"
  | "refused"
  | "notfound"
  | "unauthorized"
  | "failed";

export async function requestAcquisition(
  result: AcquisitionResult,
  query?: string,
  quality?: AcquisitionQuality,
): Promise<RequestStatus> {
  try {
    const res = await request("/acquire/request", {
      method: "POST",
      body: JSON.stringify({
        artist: result.artist,
        title: result.title,
        year: result.year,
        mbid: result.mbid,
        query: query && query.trim() ? query.trim() : undefined,
        quality: quality ?? undefined,
      }),
    });
    const body = (await res.json()) as { status?: string };
    switch (body.status) {
      case "acquired":
        return "acquired";
      case "acquiring":
        return "acquiring";
      case "pending":
        return "pending";
      case "notfound":
        return "notfound";
      default:
        return "failed";
    }
  } catch (error) {
    if (
      error instanceof ApiError &&
      (error.status === 401 || error.status === 403)
    ) {
      return "unauthorized";
    }
    return "failed";
  }
}

/** One track of a release group's tracklist. */
export type ReleaseTrack = {
  position: number;
  title: string;
  length_ms: number | null;
};

/** A release group with its tracklist, for the details dialog. */
export type ReleaseDetail = {
  mbid: string;
  title: string;
  artist: string;
  year: number | null;
  kind: string | null;
  tracks: ReleaseTrack[];
};

/** Fetch a release group's details; `null` when they cannot be had. */
export async function getAcquisitionRelease(
  mbid: string,
): Promise<ReleaseDetail | null> {
  try {
    const res = await request(
      `/acquire/release?mbid=${encodeURIComponent(mbid)}`,
    );
    if (!res.ok) return null;
    return (await res.json()) as ReleaseDetail;
  } catch {
    return null;
  }
}

// ---------------------------------------------------------------------------
// Admin: live stats, the approval queue, and gaps
// ---------------------------------------------------------------------------

/** One dashboard sample (bytes/second and queue depth). */
export type StatSample = {
  t: number;
  down_bps: number;
  up_bps: number;
  active: number;
  queued: number;
  down_bytes: number;
  up_bytes: number;
};

/** A release requested by a person, and what became of it. */
export type AcquireRequest = {
  id: string;
  artist: string;
  title: string;
  year: number | null;
  mbid: string | null;
  user: string | null;
  /** pending | approved | refused | notfound */
  status: string;
  created_at: number;
  decided_by: string | null;
};

/** The windows the admin curve can show. */
export type StatsRange = "5m" | "30m" | "1h" | "6h" | "24h";

/**
 * The dashboard series. A failure is thrown, not turned into an empty list:
 * the query keeps the curve it already has instead of replacing it with the
 * "waiting for samples" message on one bad poll.
 */
export async function getAcquisitionStats(
  range: StatsRange,
): Promise<StatSample[]> {
  const res = await request(
    `/acquire/admin/stats?range=${encodeURIComponent(range)}`,
  );
  const body = (await res.json()) as { history?: StatSample[] };
  return body.history ?? [];
}

/** The quality a new acquisition becomes. */
export type AcquisitionQuality = "source" | "flac" | "mp3-320" | "opus-160";

export type AcquisitionQualityState = {
  declared: AcquisitionQuality;
  active: AcquisitionQuality;
  locked: boolean;
  profiles: AcquisitionQuality[];
};

export async function getAcquisitionQuality(): Promise<AcquisitionQualityState | null> {
  try {
    const res = await request("/acquire/admin/quality");
    return (await res.json()) as AcquisitionQualityState;
  } catch {
    return null;
  }
}

export async function setAcquisitionQuality(
  quality: AcquisitionQuality,
): Promise<boolean> {
  try {
    await request("/acquire/admin/quality", {
      method: "POST",
      body: JSON.stringify({ quality }),
    });
    return true;
  } catch {
    return false;
  }
}

export async function getAcquisitionRequests(): Promise<AcquireRequest[]> {
  const res = await request("/acquire/admin/requests");
  const body = (await res.json()) as { requests?: AcquireRequest[] };
  return body.requests ?? [];
}

/**
 * The signed-in listener's own requests. The cards read this so "requested",
 * "awaiting approval" or "approved" survives a reload, exactly as the queue
 * behind them does. The sidecar reads the account from the bearer, so there is
 * no user to name here.
 */
export async function getMyAcquisitionRequests(): Promise<AcquireRequest[]> {
  const res = await request("/acquire/requests");
  const body = (await res.json()) as { requests?: AcquireRequest[] };
  return body.requests ?? [];
}

export async function approveAcquisitionRequest(
  id: string,
): Promise<string | null> {
  try {
    const res = await request(
      `/acquire/admin/requests/${encodeURIComponent(id)}/approve`,
      { method: "POST" },
    );
    const body = (await res.json()) as { status?: string };
    return body.status ?? null;
  } catch {
    return null;
  }
}

export async function refuseAcquisitionRequest(id: string): Promise<boolean> {
  try {
    await request(`/acquire/admin/requests/${encodeURIComponent(id)}/refuse`, {
      method: "POST",
    });
    return true;
  } catch {
    return false;
  }
}
