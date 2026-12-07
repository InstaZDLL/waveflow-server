// Acquisition over the server's own API. The sidecar is a worker behind
// `/api/v2/acquisition/worker/*`; the browser never talks to it.

import { serverUrl } from "./base";
import { ApiError, request } from "./client";

/** The four targets the worker understands. */
export type AcquisitionQuality = "source" | "flac" | "mp3-320" | "opus-160";

export const ACQUISITION_QUALITIES: AcquisitionQuality[] = [
  "source",
  "flac",
  "mp3-320",
  "opus-160",
];

export type AcquisitionStatus =
  | "pending"
  | "approved"
  | "acquiring"
  | "importing"
  | "completed"
  | "not_found"
  | "failed"
  | "refused"
  | "cancelled";

/** A MusicBrainz release group, as the server's search returns it. */
export type AcquisitionResult = {
  mbid: string;
  title: string;
  artist: string;
  year: number | null;
  kind: string | null;
  /** A signed, short-lived path; an `<img>` cannot send a bearer. */
  cover_url: string;
};

/** The front cover, through the server. The search signed the path already. */
export function acquisitionCoverUrl(coverUrl: string): string {
  return serverUrl(coverUrl);
}

export async function searchAcquisition(
  query: string,
  signal?: AbortSignal,
): Promise<AcquisitionResult[]> {
  try {
    const res = await request(
      `/api/v2/acquisition/search?q=${encodeURIComponent(query)}`,
      { signal },
    );
    if (!res.ok) return [];
    return (await res.json()) as AcquisitionResult[];
  } catch {
    return [];
  }
}

export type ReleaseTrack = {
  position: number;
  title: string;
  length_ms: number | null;
};

export type ReleaseDetail = {
  mbid: string;
  title: string;
  artist: string;
  year: number | null;
  kind: string | null;
  tracks: ReleaseTrack[];
  cover_url: string;
};

export async function getAcquisitionRelease(
  mbid: string,
): Promise<ReleaseDetail | null> {
  try {
    const res = await request(
      `/api/v2/acquisition/releases/${encodeURIComponent(mbid)}`,
    );
    if (!res.ok) return null;
    return (await res.json()) as ReleaseDetail;
  } catch {
    return null;
  }
}

export type AcquisitionRequestItem = {
  id: string;
  library_id: string;
  library_name: string;
  requested_by: string;
  decided_by: string | null;
  release_group_mbid: string | null;
  artist: string;
  title: string;
  year: number | null;
  requested_quality: AcquisitionQuality;
  quality: AcquisitionQuality | null;
  status: AcquisitionStatus;
  error_code: string | null;
  error_detail: string | null;
  progress_bytes: number | null;
  total_bytes: number | null;
  scan_id: string | null;
  created_at: number;
  updated_at: number;
  decided_at: number | null;
  started_at: number | null;
  completed_at: number | null;
};

export type AcquisitionRequests = {
  total: number;
  requests: AcquisitionRequestItem[];
};

export type AcquisitionQualityState = {
  default_quality: AcquisitionQuality;
  quality_locked: boolean;
  enabled: boolean;
  profiles: AcquisitionQuality[];
};

/** What the card shows while the request is in flight, and after. */
export type RequestStatus =
  | AcquisitionStatus
  | "unauthorized"
  | "failed"
  | "busy";

export async function requestAcquisition(
  result: AcquisitionResult,
  libraryId: string,
  quality?: AcquisitionQuality,
): Promise<RequestStatus> {
  try {
    const res = await request("/api/v2/acquisition/requests", {
      method: "POST",
      body: JSON.stringify({
        library_id: libraryId,
        mbid: result.mbid,
        requested_quality: quality ?? undefined,
      }),
    });
    if (!res.ok) {
      if (res.status === 401 || res.status === 403) return "unauthorized";
      return "failed";
    }
    const body = (await res.json()) as { status?: AcquisitionStatus };
    return body.status ?? "failed";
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

export async function getAcquisitionQuality(): Promise<AcquisitionQualityState | null> {
  try {
    const res = await request("/api/v2/acquisition/settings");
    if (!res.ok) return null;
    return (await res.json()) as AcquisitionQualityState;
  } catch {
    return null;
  }
}

export async function getAcquisitionRequests(params?: {
  status?: AcquisitionStatus;
  libraryId?: string;
  /** Every library's queue, for an instance administrator. */
  all?: boolean;
  limit?: number;
  offset?: number;
}): Promise<AcquisitionRequests> {
  const query = new URLSearchParams();
  if (params?.status) query.set("status", params.status);
  if (params?.libraryId) query.set("library_id", params.libraryId);
  if (params?.all) query.set("all", "true");
  if (params?.limit) query.set("limit", String(params.limit));
  if (params?.offset) query.set("offset", String(params.offset));
  const suffix = query.toString() ? `?${query}` : "";
  const res = await request(`/api/v2/acquisition/requests${suffix}`);
  const body = (await res.json()) as AcquisitionRequests;
  return { total: body.total ?? 0, requests: body.requests ?? [] };
}

/** This account's own requests, whatever their state. */
export async function getMyAcquisitionRequests(): Promise<
  AcquisitionRequestItem[]
> {
  const body = await getAcquisitionRequests({ limit: 100 });
  return body.requests;
}

export async function approveAcquisitionRequest(
  id: string,
  quality?: AcquisitionQuality,
): Promise<AcquisitionStatus | null> {
  try {
    const res = await request(
      `/api/v2/acquisition/requests/${encodeURIComponent(id)}/approve`,
      {
        method: "POST",
        body: JSON.stringify({ quality: quality ?? undefined }),
      },
    );
    const body = (await res.json()) as { status?: AcquisitionStatus };
    return body.status ?? null;
  } catch {
    return null;
  }
}

export async function refuseAcquisitionRequest(id: string): Promise<boolean> {
  try {
    const res = await request(
      `/api/v2/acquisition/requests/${encodeURIComponent(id)}/refuse`,
      { method: "POST" },
    );
    return res.ok;
  } catch {
    return false;
  }
}

export async function cancelAcquisitionRequest(id: string): Promise<boolean> {
  try {
    const res = await request(
      `/api/v2/acquisition/requests/${encodeURIComponent(id)}/cancel`,
      { method: "POST" },
    );
    return res.ok;
  } catch {
    return false;
  }
}
