// The registry of external workers (RFC-033), as `/api/v2/admin/workers`
// keeps it: a name unique whatever its case, a token shown once.

import type { Route } from "@playwright/test";

export type MockWorker = {
  id: string;
  name: string;
  description: string;
  max_jobs: number;
  disabled: boolean;
  protocol: string | null;
  software_name: string | null;
  software_version: string | null;
  capabilities: string[];
  created_at: number;
  updated_at: number;
  token_issued_at: number;
  last_seen_at: number | null;
  greeted_with_current_token: boolean;
};

/** The registry's state, put back by `resetWorkers` before every test. */
export const workers = {
  enabled: false,
  list: [] as MockWorker[],
  /** How many tokens were issued, so each one differs from the last. */
  issued: 0,
  /** Every write, as `METHOD path`, so one click can be told from two. */
  writes: [] as string[],
  /** Every reading of the registry fails while this is set. */
  listFails: false,
};

export function resetWorkers() {
  workers.enabled = false;
  workers.list = [];
  workers.issued = 0;
  workers.writes = [];
  workers.listFails = false;
}

/** A worker that has said hello, as the registry shows one. */
export function seenWorker(name: string): MockWorker {
  return {
    id: `worker-${name}`,
    name,
    description: "",
    max_jobs: 4,
    disabled: false,
    protocol: "1-draft",
    software_name: "fixture-worker",
    software_version: "0.1.0",
    capabilities: ["job:acquire.release", "library:deliver"],
    created_at: 1_700_000_000_000,
    updated_at: 1_700_000_000_000,
    token_issued_at: 1_700_000_000_000,
    last_seen_at: 1_700_000_100_000,
    greeted_with_current_token: true,
  };
}

const PREFIX = "/api/v2/admin/workers";

function secret() {
  workers.issued += 1;
  return `wfw_fixture-token-${workers.issued}`;
}

/** Answers the registry's routes; `false` for any other path. */
export async function workerRoutes(route: Route, url: URL): Promise<boolean> {
  if (url.pathname !== PREFIX && !url.pathname.startsWith(`${PREFIX}/`)) {
    return false;
  }
  const method = route.request().method();
  if (method !== "GET") workers.writes.push(`${method} ${url.pathname}`);
  if (url.pathname === PREFIX) {
    if (method === "POST") {
      const body = route.request().postDataJSON() as {
        name: string;
        description: string;
      };
      const taken = workers.list.some(
        (worker) => worker.name.toLowerCase() === body.name.toLowerCase(),
      );
      if (taken) {
        await route.fulfill({
          status: 409,
          json: { code: "conflict", error: "conflict" },
        });
        return true;
      }
      const created: MockWorker = {
        ...seenWorker(body.name),
        id: `worker-${workers.list.length + 1}`,
        description: body.description,
        protocol: null,
        software_name: null,
        software_version: null,
        capabilities: [],
        last_seen_at: null,
        greeted_with_current_token: false,
      };
      workers.list.push(created);
      await route.fulfill({
        status: 201,
        json: { ...created, secret: secret() },
      });
      return true;
    }
    if (workers.listFails) {
      await route.fulfill({ status: 500, json: { error: "boom" } });
      return true;
    }
    await route.fulfill({
      json: {
        enabled: workers.enabled,
        protocols: ["1-draft"],
        capabilities: ["job:acquire.release", "library:deliver"],
        workers: workers.list,
      },
    });
    return true;
  }
  const [id, rest] = url.pathname.slice(PREFIX.length + 1).split("/");
  const worker = workers.list.find((candidate) => candidate.id === id);
  if (!worker) {
    await route.fulfill({ status: 404, json: { error: "not found" } });
    return true;
  }
  if (rest === "token" && method === "POST") {
    // The same millisecond as the last hello: the panel must not read the
    // dates, only whether the new token has said hello.
    worker.token_issued_at = worker.last_seen_at ?? 0;
    worker.greeted_with_current_token = false;
    await route.fulfill({ json: { ...worker, secret: secret() } });
    return true;
  }
  if (method === "PATCH") {
    Object.assign(worker, route.request().postDataJSON());
    await route.fulfill({ json: worker });
    return true;
  }
  if (method === "DELETE") {
    workers.list = workers.list.filter((candidate) => candidate !== worker);
    await route.fulfill({ status: 204, body: "" });
    return true;
  }
  await route.fulfill({ status: 405, json: { error: "method not allowed" } });
  return true;
}
