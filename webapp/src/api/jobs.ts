import { call } from "./client";

// A library's dealings with external workers (RFC-033), as its owners and
// managers see them: what each worker is granted, what happens to a new job
// of each kind, and the jobs themselves.

/** A registered worker, with what one library grants it. */
export type LibraryWorker = {
  worker_id: string;
  name: string;
  description: string;
  /** Turned off by an administrator: nothing it is granted is in force. */
  disabled: boolean;
  last_seen_at: number | null;
  /** What it declared at its last `hello` that the server recognises. */
  declared: string[];
  /** What this library grants it. */
  granted: string[];
  /** Declared under its current token, granted, and the worker enabled. */
  in_force: string[];
};

/**
 * What happens to a new job of one kind: `off`, the kind cannot be asked for
 * here; `manual`, an owner or a manager approves each job; `auto`, a job is
 * queued as soon as its edition is named.
 */
export type JobPolicyValue = "off" | "manual" | "auto";

export type JobPolicy = { kind: string; policy: JobPolicyValue };

/**
 * A job's state. The first five are live; a server newer than this client
 * may name one more, which the screens show as it is spelled.
 */
export type JobState =
  | "pending"
  | "queued"
  | "claimed"
  | "delivering"
  | "publishing"
  | "succeeded"
  | "not_found"
  | "failed"
  | "refused"
  | "cancelled"
  | "expired"
  | "merged";

/** One track of an edition, as MusicBrainz lists it. */
export type ReleaseTrack = {
  track_mbid: string;
  recording_mbid: string;
  disc: number;
  position: number;
  title: string;
  length_ms: number | null;
};

/** The edition a job was approved with, frozen into it. */
export type ReleaseEdition = {
  release_mbid: string;
  title: string;
  artist: string;
  tracks: ReleaseTrack[];
};

/** One member's request on a job. */
export type JobRequest = {
  id: string;
  user_id: string;
  /** `null` once the account is gone. */
  username: string | null;
  /** The edition this request named, if it named one. */
  release_mbid: string | null;
  title: string;
  artist: string;
  note: string;
  created_at: number;
  withdrawn_at: number | null;
};

/** What a job's manifest delivered of its edition. */
export type JobDelivery = {
  delivered: number;
  total: number;
  missing: ReleaseTrack[];
  files: { track_mbid: string; track_id: string | null }[];
};

export type Job = {
  id: string;
  kind: string;
  library_id: string;
  state: JobState | (string & {});
  release_group_mbid: string | null;
  release_mbid: string | null;
  /** For a release, `{ release }` once its edition is frozen. */
  payload: { release?: ReleaseEdition } | null;
  attempts: number;
  /** The worker holding the job's attempt. */
  worker: { id: string; name: string } | null;
  phase: string | null;
  progress_bytes: number | null;
  progress_total: number | null;
  error_code: string | null;
  error_detail: string | null;
  /** The requests still standing. */
  requests: JobRequest[];
  withdrawn_requests: number;
  created_at: number;
  updated_at: number;
  queued_at: number | null;
  decided_at: number | null;
  finished_at: number | null;
  /** The job its requests went to, for one that ended `merged`. */
  merged_into: string | null;
  delivery: JobDelivery | null;
  /** Why its publication stopped, while it is `publishing`. */
  publication_blocked: string | null;
  publication_blocked_at: number | null;
};

/** The newest first; `next_cursor` is `null` on the last page. */
export type JobPage = { jobs: Job[]; next_cursor: string | null };

const library = (libraryId: string) =>
  `/api/v2/libraries/${encodeURIComponent(libraryId)}`;
const job = (libraryId: string, jobId: string) =>
  `${library(libraryId)}/jobs/${encodeURIComponent(jobId)}`;

/** Owners and managers of the library only, as every route below. */
export const listLibraryWorkers = (libraryId: string) =>
  call<LibraryWorker[]>(`${library(libraryId)}/workers`);

/**
 * Replaces what the library grants a worker; an empty list grants nothing.
 * `expected` is the grant as it was read, the worker's `granted`: when it is
 * no longer the grant, the server writes nothing and answers 412
 * `worker_grant_moved`, so a change made on an old reading does not hand
 * back what was taken away.
 */
export const grantLibraryWorker = (
  libraryId: string,
  workerId: string,
  capabilities: string[],
  expected?: string[],
) =>
  call<LibraryWorker>(
    `${library(libraryId)}/workers/${encodeURIComponent(workerId)}`,
    {
      method: "PUT",
      body: JSON.stringify(
        expected ? { capabilities, expected } : { capabilities },
      ),
    },
  );

export const getJobPolicies = (libraryId: string) =>
  call<JobPolicy[]>(`${library(libraryId)}/job-policies`);

export const putJobPolicies = (libraryId: string, policies: JobPolicy[]) =>
  call<JobPolicy[]>(`${library(libraryId)}/job-policies`, {
    method: "PUT",
    body: JSON.stringify({ policies }),
  });

/** How many jobs one page holds. */
export const JOB_PAGE = 100;

/**
 * A page of the library's jobs, the newest first: every state, or only
 * `state`, and after `cursor` when a page before it handed one back.
 */
export const listLibraryJobs = (
  libraryId: string,
  page: { state?: JobState; cursor?: string } = {},
  signal?: AbortSignal,
) =>
  call<JobPage>(
    `${library(libraryId)}/jobs?${new URLSearchParams({
      limit: String(JOB_PAGE),
      ...(page.state ? { state: page.state } : {}),
      ...(page.cursor ? { cursor: page.cursor } : {}),
    })}`,
    { signal },
  );

/**
 * Queues a pending job with its edition, which the server reads from
 * MusicBrainz. `releaseMbid` may be left out for a job whose request named
 * its edition.
 */
export const approveLibraryJob = (
  libraryId: string,
  jobId: string,
  releaseMbid?: string,
) =>
  call<Job>(`${job(libraryId, jobId)}/approve`, {
    method: "POST",
    body: JSON.stringify(releaseMbid ? { release_mbid: releaseMbid } : {}),
  });

/** Ends a job no worker holds yet. */
export const refuseLibraryJob = (libraryId: string, jobId: string) =>
  call<Job>(`${job(libraryId, jobId)}/refuse`, { method: "POST" });

/** Ends a job, even one a worker holds, until it is `publishing`. */
export const cancelLibraryJob = (libraryId: string, jobId: string) =>
  call<Job>(`${job(libraryId, jobId)}/cancel`, { method: "POST" });

/** Publishes again a publication that stopped. */
export const retryJobPublication = (libraryId: string, jobId: string) =>
  call<Job>(`${job(libraryId, jobId)}/publication/retry`, { method: "POST" });

/** Gives a stopped publication up: its files go and the job ends `failed`. */
export const abandonJobPublication = (libraryId: string, jobId: string) =>
  call<Job>(`${job(libraryId, jobId)}/publication/abandon`, {
    method: "POST",
  });
