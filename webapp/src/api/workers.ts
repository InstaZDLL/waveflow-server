import { call } from "./client";

/** A registered external worker (RFC-033), as the administration screen reads it. */
export type Worker = {
  id: string;
  name: string;
  description: string;
  max_jobs: number;
  disabled: boolean;
  /** The protocol agreed on at its last `hello`; `null` before one, or when none was shared. */
  protocol: string | null;
  software_name: string | null;
  software_version: string | null;
  /** The capabilities it declared that this server recognises. */
  capabilities: string[];
  created_at: number;
  updated_at: number;
  token_issued_at: number;
  last_seen_at: number | null;
  /** Whether it has said hello with its current token. */
  greeted_with_current_token: boolean;
};

/**
 * The registry. `enabled` is `WAVEFLOW_WORKERS`: off, no worker can say
 * `hello`, but the registry is still kept.
 */
export type WorkerRegistry = {
  enabled: boolean;
  protocols: string[];
  capabilities: string[];
  workers: Worker[];
};

/** A worker with its token, which is shown here once and never again. */
export type WorkerWithSecret = Worker & { secret: string };

export type WorkerChange = {
  name?: string;
  description?: string;
  max_jobs?: number;
  disabled?: boolean;
};

const WORKERS = "/api/v2/admin/workers";
const worker = (id: string) => `${WORKERS}/${encodeURIComponent(id)}`;

/** Administrators only. */
export const listWorkers = () => call<WorkerRegistry>(WORKERS);

export const registerWorker = (
  name: string,
  description: string,
  maxJobs?: number,
) =>
  call<WorkerWithSecret>(WORKERS, {
    method: "POST",
    body: JSON.stringify({ name, description, max_jobs: maxJobs }),
  });

export const updateWorker = (id: string, change: WorkerChange) =>
  call<Worker>(worker(id), {
    method: "PATCH",
    body: JSON.stringify(change),
  });

/** A new token, once; the old one stops working at once. */
export const rotateWorkerToken = (id: string) =>
  call<WorkerWithSecret>(`${worker(id)}/token`, { method: "POST" });

export const deleteWorker = (id: string) =>
  call<void>(worker(id), { method: "DELETE" });
