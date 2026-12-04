// The acquisition sidecar, as the web client sees it (WaveFlow Acquisition).
//
// Search and covers are public to signed-in viewers; requesting and the admin
// dashboard carry the WaveFlow session bearer, which the sidecar verifies
// against the library server to learn whether the caller is an administrator.

import { serverUrl } from "./base";
import { session } from "./client";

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

function authHeaders(): Record<string, string> {
  const headers: Record<string, string> = {
    "content-type": "application/json",
  };
  const token = session?.access_token;
  if (token) headers.authorization = `Bearer ${token}`;
  return headers;
}

/** Ask MusicBrainz (through the sidecar) for release groups matching `query`. */
export async function searchAcquisition(
  query: string,
  signal?: AbortSignal,
): Promise<AcquisitionResult[]> {
  try {
    const res = await fetch(
      serverUrl(`/acquire/search?q=${encodeURIComponent(query)}`),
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
  | "approved"
  | "pending"
  | "refused"
  | "notfound"
  | "unauthorized"
  | "failed";

export async function requestAcquisition(
  result: AcquisitionResult,
): Promise<RequestStatus> {
  try {
    const res = await fetch(serverUrl("/acquire/request"), {
      method: "POST",
      headers: authHeaders(),
      body: JSON.stringify({
        artist: result.artist,
        title: result.title,
        year: result.year,
        mbid: result.mbid,
        user: session?.user.username,
      }),
    });
    if (res.status === 401 || res.status === 403) return "unauthorized";
    if (!res.ok) return "failed";
    const body = (await res.json()) as { status?: string };
    switch (body.status) {
      case "acquired":
        return "acquired";
      case "pending":
        return "pending";
      case "notfound":
        return "notfound";
      default:
        return "failed";
    }
  } catch {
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
    const res = await fetch(
      serverUrl(`/acquire/release?mbid=${encodeURIComponent(mbid)}`),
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

export async function getAcquisitionStats(
  range: StatsRange,
): Promise<StatSample[]> {
  try {
    const res = await fetch(
      serverUrl(`/acquire/admin/stats?range=${encodeURIComponent(range)}`),
      { headers: authHeaders() },
    );
    if (!res.ok) return [];
    const body = (await res.json()) as { history?: StatSample[] };
    return body.history ?? [];
  } catch {
    return [];
  }
}

export async function getAcquisitionRequests(): Promise<AcquireRequest[]> {
  try {
    const res = await fetch(serverUrl("/acquire/admin/requests"), {
      headers: authHeaders(),
    });
    if (!res.ok) return [];
    const body = (await res.json()) as { requests?: AcquireRequest[] };
    return body.requests ?? [];
  } catch {
    return [];
  }
}

/**
 * The signed-in listener's own requests. The cards read this so "requested",
 * "awaiting approval" or "approved" survives a reload, exactly as the queue
 * behind them does.
 */
export async function getMyAcquisitionRequests(
  user: string,
): Promise<AcquireRequest[]> {
  if (!user) return [];
  try {
    const res = await fetch(
      serverUrl(`/acquire/requests?user=${encodeURIComponent(user)}`),
      { headers: authHeaders() },
    );
    if (!res.ok) return [];
    const body = (await res.json()) as { requests?: AcquireRequest[] };
    return body.requests ?? [];
  } catch {
    return [];
  }
}

export async function approveAcquisitionRequest(
  id: string,
): Promise<string | null> {
  try {
    const res = await fetch(
      serverUrl(`/acquire/admin/requests/${encodeURIComponent(id)}/approve`),
      { method: "POST", headers: authHeaders() },
    );
    if (!res.ok) return null;
    const body = (await res.json()) as { status?: string };
    return body.status ?? null;
  } catch {
    return null;
  }
}

export async function refuseAcquisitionRequest(id: string): Promise<boolean> {
  try {
    const res = await fetch(
      serverUrl(`/acquire/admin/requests/${encodeURIComponent(id)}/refuse`),
      { method: "POST", headers: authHeaders() },
    );
    return res.ok;
  } catch {
    return false;
  }
}
