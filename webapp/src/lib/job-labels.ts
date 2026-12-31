// What is said of a job on more than one screen: the one where a library
// decides its jobs, the one where a member follows a request, and the overview
// that counts what waits.

import type { Job } from "../api";
import type { TranslationKey } from "../state/i18n";

/** Whether a publication has stopped and waits for a decision. */
export function blocked(job: Job): boolean {
  return job.state === "publishing" && job.publication_blocked !== null;
}

export const PHASE_LABEL: Record<string, TranslationKey> = {
  searching: "jobs.phase.searching",
  downloading: "jobs.phase.downloading",
  converting: "jobs.phase.converting",
  delivering: "jobs.phase.delivering",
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
 * Where a request stands, in the words of the member who made it: a job
 * "to decide" on the screen of those who decide is one "awaiting approval"
 * on theirs. A state this client does not know has no words here, and is
 * shown as the server spells it.
 */
export const REQUEST_STATE_LABEL: Record<string, TranslationKey> = {
  pending: "requests.state.pending",
  queued: "requests.state.queued",
  claimed: "requests.state.claimed",
  delivering: "requests.state.delivering",
  publishing: "requests.state.publishing",
  succeeded: "requests.state.succeeded",
  not_found: "requests.state.notFound",
  failed: "requests.state.failed",
  refused: "requests.state.refused",
  cancelled: "requests.state.cancelled",
  expired: "requests.state.expired",
  merged: "requests.state.merged",
};

/**
 * The badge's colour, in the classes the health badges use: waiting on
 * somebody is a warning, under way or done is good, a failure is a danger,
 * and an outcome somebody chose carries none.
 */
export function requestTone(state: string): string {
  if (state === "pending") return "health-degraded";
  if (
    state === "queued" ||
    state === "claimed" ||
    state === "delivering" ||
    state === "publishing" ||
    state === "succeeded"
  ) {
    return "health-healthy";
  }
  if (state === "failed" || state === "not_found" || state === "expired") {
    return "health-broken";
  }
  return "";
}
