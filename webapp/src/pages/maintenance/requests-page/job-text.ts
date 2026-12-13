// What a job says about itself on the review screen, kept apart from the
// components so it can be tested without drawing them.

import type { Job } from "../../../api";
import type { TranslationKey } from "../../../state/i18n";

/** Where a job stands on the review screen. */
export type JobGroup = "decide" | "running" | "done";

const RUNNING = new Set(["queued", "claimed", "delivering", "publishing"]);

/**
 * A state this client does not know is a finished one: it offers no decision
 * and shows the state as the server spelled it, which is what an older client
 * owes a newer server.
 */
export function jobGroup(job: Job): JobGroup {
  if (job.state === "pending") return "decide";
  return RUNNING.has(job.state) ? "running" : "done";
}

/**
 * Whether one reading of a job is later than another, told from what each
 * says and not from when it arrived, since two answers can cross on their
 * way. The job's own date settles it when the job was written: the server
 * moves it forward at every write of a job, and never back. A request that
 * joins a job, or is withdrawn while another stands, changes who asked
 * without writing the job: then the requests ever made settle it, and the
 * ones withdrawn after them. Both counts only grow under one date, since an
 * account removed with its requests dates the job again. A worker renamed
 * or deleted is told by neither, and shows in the next reading.
 */
function later(job: Job, than: Job): boolean {
  if (job.updated_at !== than.updated_at) {
    return job.updated_at > than.updated_at;
  }
  const made = (read: Job) => read.requests.length + read.withdrawn_requests;
  if (made(job) !== made(than)) return made(job) > made(than);
  return job.withdrawn_requests > than.withdrawn_requests;
}

/**
 * One list from several readings, each job once, as its latest reading has
 * it, the newest job first. The readings are taken a moment apart, so a job
 * decided in between is pending in one and queued in another.
 */
export function mergedJobs(...readings: Job[][]): Job[] {
  const byId = new Map<string, Job>();
  for (const job of readings.flat()) {
    const seen = byId.get(job.id);
    if (!seen || later(job, seen)) byId.set(job.id, job);
  }
  return [...byId.values()].sort(
    (left, right) =>
      right.created_at - left.created_at || left.id.localeCompare(right.id),
  );
}

/** Whether a publication has stopped and waits for a decision. */
export function blocked(job: Job): boolean {
  return job.state === "publishing" && job.publication_blocked !== null;
}

/**
 * The record a job is about, as its frozen edition names it, or else as the
 * first request did. A job is created by a request, so there is one unless
 * everybody withdrew and the server has not said so yet.
 */
export function jobSubject(job: Job): { title: string; artist: string } {
  const edition = job.payload?.release;
  if (edition) return { title: edition.title, artist: edition.artist };
  const [request] = job.requests;
  return { title: request?.title ?? "", artist: request?.artist ?? "" };
}

export const STATE_LABEL: Record<string, TranslationKey> = {
  pending: "jobs.state.pending",
  queued: "jobs.state.queued",
  claimed: "jobs.state.claimed",
  delivering: "jobs.state.delivering",
  publishing: "jobs.state.publishing",
  succeeded: "jobs.state.succeeded",
  not_found: "jobs.state.notFound",
  failed: "jobs.state.failed",
  refused: "jobs.state.refused",
  cancelled: "jobs.state.cancelled",
  expired: "jobs.state.expired",
  merged: "jobs.state.merged",
};

export const PHASE_LABEL: Record<string, TranslationKey> = {
  searching: "jobs.phase.searching",
  downloading: "jobs.phase.downloading",
  converting: "jobs.phase.converting",
  delivering: "jobs.phase.delivering",
};

/** Why a publication stopped (RFC-033 decision 6). */
export const BLOCKED_LABEL: Record<string, TranslationKey> = {
  final_path_taken: "jobs.blocked.finalPathTaken",
  file_missing: "jobs.blocked.fileMissing",
  unreadable: "jobs.blocked.unreadable",
  file_changed: "jobs.blocked.fileChanged",
  disk_error: "jobs.blocked.diskError",
  server_error: "jobs.blocked.serverError",
};

/** Why a job ended without its record: a worker's reason, or the server's. */
export const ERROR_LABEL: Record<string, TranslationKey> = {
  unavailable: "jobs.error.unavailable",
  quality_unavailable: "jobs.error.qualityUnavailable",
  rejected_content: "jobs.error.rejectedContent",
  timed_out: "jobs.error.timedOut",
  internal: "jobs.error.internal",
  publication_abandoned: "jobs.error.publicationAbandoned",
  edition_unknown: "jobs.error.editionUnknown",
  edition_not_in_group: "jobs.error.editionNotInGroup",
};

/**
 * The badge's colour: the classes the health badges already use. Waiting on
 * somebody is a warning, a stopped publication or a failure is a danger, and
 * an outcome somebody chose carries none.
 */
export function stateTone(job: Job): string {
  if (blocked(job)) return "health-broken";
  if (job.state === "pending") return "health-degraded";
  if (RUNNING.has(job.state) || job.state === "succeeded") {
    return "health-healthy";
  }
  if (
    job.state === "failed" ||
    job.state === "not_found" ||
    job.state === "expired"
  ) {
    return "health-broken";
  }
  return "";
}

/**
 * How far a transfer is, for a `<progress>`: `null` when the worker gave no
 * total, or figures that make no fraction.
 */
export function progressOf(job: Job): { value: number; max: number } | null {
  const { progress_bytes: value, progress_total: max } = job;
  if (value === null || max === null || max <= 0 || value < 0) return null;
  return { value: Math.min(value, max), max };
}

/** A track's length as `m:ss`, or nothing when MusicBrainz lists none. */
export function trackLength(ms: number | null): string {
  if (ms === null || ms < 0) return "";
  const seconds = Math.round(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}
