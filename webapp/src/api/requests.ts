import { call } from "./client";
import type { JobDelivery, JobState } from "./jobs";

// What a member asks a library for (RFC-033), as the member sees it: where
// asking is offered, the asking itself, and what became of each request.

/**
 * A kind a library takes requests of, and that a worker could fetch and
 * deliver there.
 */
export type RequestableKind = {
  /** Such as `acquire.release`. */
  kind: string;
  /**
   * Whether a worker that could take it called the server in the last five
   * minutes. A request made while none did waits until one comes back.
   */
  worker_online: boolean;
};

/** What the caller may ask for, in every library they belong to. */
export type RequestCapabilities = {
  libraries: { library_id: string; job_kinds: RequestableKind[] }[];
};

/** The kind that fetches a record: the one this release of the server does. */
export const RELEASE_KIND = "acquire.release";

/** The longest note a request carries. */
export const REQUEST_NOTE_MAX = 500;

export const getRequestCapabilities = (signal?: AbortSignal) =>
  call<RequestCapabilities>("/api/v2/capabilities", { signal });

/** The job a request follows, as far as the member is told. */
export type RequestJob = {
  id: string;
  state: JobState | (string & {});
  /** The edition frozen at approval, once there is one. */
  release_mbid: string | null;
  /** What the worker last said it was doing. */
  phase: string | null;
  error_code: string | null;
  /** What was delivered of the edition, once the worker said. */
  delivery: JobDelivery | null;
};

/** One request of the caller's. */
export type MemberRequest = {
  id: string;
  library_id: string;
  kind: string;
  release_group_mbid: string | null;
  release_mbid: string | null;
  title: string;
  artist: string;
  note: string;
  created_at: number;
  /** When the member withdrew it; `null` while it stands. */
  withdrawn_at: number | null;
  job: RequestJob;
};

/** The newest first; `next_cursor` is `null` on the last page. */
export type MemberRequestPage = {
  requests: MemberRequest[];
  next_cursor: string | null;
};

/** How many requests a page of the caller's list holds. */
export const REQUEST_PAGE = 100;

/** A page of the caller's own requests, in every library they belong to. */
export const listMyRequests = (
  page: { cursor?: string; limit?: number } = {},
  signal?: AbortSignal,
) =>
  call<MemberRequestPage>(
    `/api/v2/requests?${new URLSearchParams({
      limit: String(page.limit ?? REQUEST_PAGE),
      ...(page.cursor ? { cursor: page.cursor } : {}),
    })}`,
    { signal },
  );

/** A record to ask a library for: its release group, and what to show. */
export type RecordRequest = {
  libraryId: string;
  releaseGroup: string;
  title: string;
  artist: string;
  note: string;
};

/**
 * Asks a library for a record. The edition is left to whoever approves:
 * the request names the release group alone.
 */
export const requestRecord = (request: RecordRequest, signal?: AbortSignal) =>
  call<MemberRequest>("/api/v2/requests", {
    method: "POST",
    signal,
    body: JSON.stringify({
      library_id: request.libraryId,
      kind: RELEASE_KIND,
      release_group_mbid: request.releaseGroup,
      title: request.title,
      artist: request.artist,
      note: request.note,
    }),
  });

/** Withdraws a request of the caller's. */
export const withdrawRequest = (requestId: string) =>
  call<void>(`/api/v2/requests/${encodeURIComponent(requestId)}`, {
    method: "DELETE",
  });
