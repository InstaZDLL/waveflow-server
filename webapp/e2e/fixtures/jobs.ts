// A library's requests (RFC-033) as its owners and managers reach them: the
// workers it grants, the policy of each kind, its jobs and their decisions,
// and the catalogue search an edition is chosen from.

import type { Route } from "@playwright/test";

export type MockLibraryWorker = {
  worker_id: string;
  name: string;
  description: string;
  disabled: boolean;
  last_seen_at: number | null;
  declared: string[];
  granted: string[];
  in_force: string[];
};

export type MockRelease = {
  release_mbid: string;
  title: string;
  artist: string;
  date: string | null;
  country: string | null;
  status: string | null;
  track_count: number | null;
  release_group: {
    release_group_mbid: string;
    title: string | null;
    primary_type: string | null;
    secondary_types: string[];
    first_release_date: string | null;
  };
};

export type MockJob = {
  id: string;
  kind: string;
  library_id: string;
  state: string;
  release_group_mbid: string | null;
  release_mbid: string | null;
  payload: unknown;
  attempts: number;
  worker: { id: string; name: string } | null;
  phase: string | null;
  progress_bytes: number | null;
  progress_total: number | null;
  error_code: string | null;
  error_detail: string | null;
  requests: {
    id: string;
    user_id: string;
    username: string | null;
    release_mbid: string | null;
    title: string;
    artist: string;
    note: string;
    created_at: number;
    withdrawn_at: number | null;
  }[];
  withdrawn_requests: number;
  created_at: number;
  updated_at: number;
  queued_at: number | null;
  decided_at: number | null;
  finished_at: number | null;
  merged_into: string | null;
  delivery: unknown;
  publication_blocked: string | null;
  publication_blocked_at: number | null;
};

export const GROUP = "11111111-1111-4111-8111-111111111111";
export const OTHER_GROUP = "22222222-2222-4222-8222-222222222222";
export const STANDARD = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
export const DELUXE = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
export const ELSEWHERE = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";

/** The state, put back by `resetJobs` before every test. */
export const jobs = {
  policies: [] as { kind: string; policy: string }[],
  workers: [] as MockLibraryWorker[],
  list: [] as MockJob[],
  /** Every release MusicBrainz knows, whatever its group. */
  releases: [] as MockRelease[],
  /** MusicBrainz cannot be asked while this is set. */
  catalogueDown: false,
  /** The status the next decision is refused with, once. */
  refuseNext: null as number | null,
  /** The state the job that decision was about is found in afterwards. */
  movedTo: null as string | null,
  /** What a decision waits for before it is answered, as on MusicBrainz. */
  held: null as Promise<void> | null,
  /** What the lookup of one edition waits for before it is answered. */
  lookupHeld: null as Promise<void> | null,
  /**
   * What another manager does to the grants each time the workers have been
   * read, until the test takes it away.
   */
  afterWorkersRead: null as (() => void) | null,
  /**
   * What `library-1` takes requests of, as a member is told: nothing, unless
   * a test says so.
   */
  offered: [] as { kind: string; worker_online: boolean }[],
  /**
   * What the library holds, of which its search answers what the needle
   * names; nothing, unless set.
   */
  found: { artists: [], albums: [], songs: [] } as {
    artists: unknown[];
    albums: unknown[];
    songs: unknown[];
  },
  /** Every search of the library, as its query string. */
  librarySearches: [] as string[],
  /** The library cannot say what it holds while this is set. */
  holdingsDown: false,
  /** The signed-in member's own requests, the newest first. */
  mine: [] as MockMemberRequest[],
  /**
   * What the next reading of what the library offers waits for, once, with
   * the answer it had when it was asked.
   */
  capabilitiesHeld: null as Promise<void> | null,
  /** Whether a reading has taken that wait, its answer made already. */
  capabilitiesTaken: false,
  /** Whether that reading was answered since, or found given up. */
  capabilitiesAnswered: false,
  /** What a request waits for before the server answers it. */
  requestHeld: null as Promise<void> | null,
  /** What a page of the member's requests after the first waits for. */
  olderRequestsHeld: null as Promise<void> | null,
  /** What the next request is refused with, once. */
  refuseRequest: null as { status: number; code: string } | null,
  /** Every write, as `METHOD path body`, so one click can be told from two. */
  writes: [] as string[],
  /** Every search, as its query string. */
  searches: [] as string[],
};

export function resetJobs() {
  jobs.policies = [];
  jobs.workers = [];
  jobs.list = [];
  jobs.releases = [
    release(STANDARD, GROUP, "Fixture Album", "1999-03-01", 2),
    release(DELUXE, GROUP, "Fixture Album (Deluxe)", "2009", 3),
    release(ELSEWHERE, OTHER_GROUP, "Another Record", "2001", 1),
  ];
  jobs.catalogueDown = false;
  jobs.offered = [];
  jobs.found = { artists: [], albums: [], songs: [] };
  jobs.mine = [];
  jobs.capabilitiesHeld = null;
  jobs.capabilitiesTaken = false;
  jobs.capabilitiesAnswered = false;
  jobs.requestHeld = null;
  jobs.librarySearches = [];
  jobs.holdingsDown = false;
  jobs.olderRequestsHeld = null;
  jobs.refuseRequest = null;
  jobs.afterWorkersRead = null;
  jobs.refuseNext = null;
  jobs.movedTo = null;
  jobs.held = null;
  jobs.lookupHeld = null;
  jobs.writes = [];
  jobs.searches = [];
}

export function release(
  mbid: string,
  group: string,
  title: string,
  date: string,
  tracks: number,
): MockRelease {
  return {
    release_mbid: mbid,
    title,
    artist: "Fixture Artist",
    date,
    country: "FR",
    status: "Official",
    track_count: tracks,
    release_group: {
      release_group_mbid: group,
      title: "Fixture Album",
      primary_type: "Album",
      secondary_types: [],
      first_release_date: "1999",
    },
  };
}

/** A worker that declared what a release job needs, granted nothing yet. */
export function fetcher(name: string): MockLibraryWorker {
  return {
    worker_id: `worker-${name}`,
    name,
    description: "Finds records",
    disabled: false,
    last_seen_at: 1_700_000_100_000,
    declared: ["job:acquire.release", "library:deliver"],
    granted: [],
    in_force: [],
  };
}

/** A job one member asked for, waiting for a decision. */
export function pendingJob(id: string, title: string): MockJob {
  return {
    id,
    kind: "acquire.release",
    library_id: "library-1",
    state: "pending",
    release_group_mbid: GROUP,
    release_mbid: null,
    payload: null,
    attempts: 0,
    worker: null,
    phase: null,
    progress_bytes: null,
    progress_total: null,
    error_code: null,
    error_detail: null,
    requests: [
      {
        id: `${id}-request`,
        user_id: "user-mina",
        username: "mina",
        release_mbid: null,
        title,
        artist: "Fixture Artist",
        note: "For the road trip",
        created_at: 1_700_000_000_000,
        withdrawn_at: null,
      },
    ],
    withdrawn_requests: 0,
    created_at: 1_700_000_000_000,
    updated_at: 1_700_000_000_000,
    queued_at: null,
    decided_at: null,
    finished_at: null,
    merged_into: null,
    delivery: null,
    publication_blocked: null,
    publication_blocked_at: null,
  };
}

function tracks(count: number) {
  return Array.from({ length: count }, (_, index) => ({
    track_mbid: `track-${index + 1}`,
    recording_mbid: `recording-${index + 1}`,
    disc: 1,
    position: index + 1,
    title: `Track ${index + 1}`,
    length_ms: 200_000 + index * 1000,
  }));
}

const SEARCH = "/api/v2/catalog-search/releases";
const LIBRARY =
  /^\/api\/v2\/libraries\/([^/]+)\/(workers|job-policies|jobs)(?:\/(.+))?$/;

async function catalogue(route: Route, url: URL) {
  if (url.pathname !== SEARCH && jobs.lookupHeld !== null) {
    await jobs.lookupHeld;
  }
  if (jobs.catalogueDown) {
    await route.fulfill({
      status: 503,
      json: { code: "musicbrainz_unavailable", error: "unavailable" },
    });
    return;
  }
  if (url.pathname === SEARCH) {
    jobs.searches.push(url.search);
    const group = url.searchParams.get("release_group");
    // As MusicBrainz is asked: a release by its title, and by its artist
    // when one is given. Words elsewhere in a record find nothing.
    const title = (url.searchParams.get("q") ?? "").toLowerCase();
    const artist = (url.searchParams.get("artist") ?? "").toLowerCase();
    await route.fulfill({
      json: {
        releases: jobs.releases.filter(
          (candidate) =>
            (group === null ||
              candidate.release_group.release_group_mbid === group) &&
            (candidate.title.toLowerCase().includes(title) ||
              (candidate.release_group.title ?? "")
                .toLowerCase()
                .includes(title)) &&
            candidate.artist.toLowerCase().includes(artist),
        ),
      },
    });
    return;
  }
  const mbid = url.pathname.slice(SEARCH.length + 1);
  const found = jobs.releases.find(
    (candidate) => candidate.release_mbid === mbid,
  );
  if (!found) {
    await route.fulfill({ status: 404, json: { error: "not found" } });
    return;
  }
  await route.fulfill({
    json: { ...found, tracks: tracks(found.track_count ?? 0) },
  });
}

/** Applies a decision to a job as the server would. */
function decide(job: MockJob, decision: string, body: unknown) {
  // A decision dates the job again, as every write of the server's does.
  job.updated_at += 1;
  if (decision === "approve") {
    const named = (body as { release_mbid?: string } | null)?.release_mbid;
    job.state = "queued";
    job.release_mbid = named ?? job.release_mbid;
    job.queued_at = job.updated_at;
  } else if (decision === "refuse") job.state = "refused";
  else if (decision === "cancel") job.state = "cancelled";
  else if (decision === "publication/retry") job.publication_blocked = null;
  else if (decision === "publication/abandon") {
    job.state = "failed";
    job.error_code = "publication_abandoned";
    // The reason it had stopped for, as the server keeps it.
    job.error_detail = job.publication_blocked;
    job.publication_blocked = null;
  }
}

/** A request of the signed-in member's, with the job it follows. */
export type MockMemberRequest = {
  id: string;
  library_id: string;
  kind: string;
  release_group_mbid: string | null;
  release_mbid: string | null;
  title: string;
  artist: string;
  note: string;
  created_at: number;
  withdrawn_at: number | null;
  job: {
    id: string;
    state: string;
    release_mbid: string | null;
    phase: string | null;
    error_code: string | null;
    delivery: MockJob["delivery"];
  };
};

/** A request the member made for a record, its job in `state`. */
export function memberRequest(
  id: string,
  title: string,
  state: string,
  over: Partial<MockMemberRequest> = {},
): MockMemberRequest {
  return {
    id,
    library_id: "library-1",
    kind: "acquire.release",
    release_group_mbid: `group-of-${id}`,
    release_mbid: null,
    title,
    artist: "Fixture Artist",
    note: "",
    created_at: 1_700_000_000_000,
    withdrawn_at: null,
    job: {
      id: `${id}-job`,
      state,
      release_mbid: null,
      phase: null,
      error_code: null,
      delivery: null,
    },
    ...over,
  };
}

const REQUESTS = "/api/v2/requests";

/** What a member asks, and what they are told can be asked. */
async function memberRoutes(route: Route, url: URL): Promise<boolean> {
  const method = route.request().method();
  if (url.pathname === "/api/v2/capabilities") {
    const json = {
      libraries: [{ library_id: "library-1", job_kinds: jobs.offered }],
    };
    const held = jobs.capabilitiesHeld;
    if (held !== null) {
      jobs.capabilitiesHeld = null;
      jobs.capabilitiesTaken = true;
      await held;
      // The page may have given this reading up meanwhile.
      await route.fulfill({ json }).catch(() => {});
      jobs.capabilitiesAnswered = true;
      return true;
    }
    await route.fulfill({ json });
    return true;
  }
  if (url.pathname === "/api/v2/search") {
    jobs.librarySearches.push(url.search);
    const limit = Number(url.searchParams.get("limit") ?? 100);
    // The answer a search of what the library holds asks for, as long as
    // the server gives one, is the one a test can have fail.
    if (jobs.holdingsDown && limit > 100) {
      await route.fulfill({ status: 500, json: { code: "internal" } });
      return true;
    }
    // As the server's index reads a needle: every word of it has to be a
    // word of the title, the album or an artist, the last one only to
    // begin one, sixteen words at most, in one library when one is named,
    // and a hundred of each kind are answered unless more are asked for.
    // A word of signs alone, such as "&", is in no row of the index: with
    // one the server answers nothing at all.
    const library = url.searchParams.get("library_id");
    const words = (text: string) =>
      text
        .toLowerCase()
        .normalize("NFD")
        .replace(/[\u0300-\u036f]/g, "")
        .split(/[^\p{L}\p{N}]+/u)
        .filter(Boolean);
    const needle = url.searchParams.get("q") ?? "";
    const terms = words(needle).slice(0, 16);
    const unanswerable = needle
      .split(/\s+/)
      .filter(Boolean)
      .some((word) => !/[\p{L}\p{N}]/u.test(word));
    const named = (thing: unknown) => {
      const held = thing as Record<string, string | null | undefined>;
      if (unanswerable) return false;
      if (library && held.library_id && held.library_id !== library) {
        return false;
      }
      const said = words(
        [held.title, held.name, held.artist, held.album]
          .filter(Boolean)
          .join(" "),
      );
      return terms.every((term, at) =>
        said.some((word) =>
          at === terms.length - 1 ? word.startsWith(term) : word === term,
        ),
      );
    };
    await route.fulfill({
      json: {
        artists: jobs.found.artists.filter(named).slice(0, limit),
        albums: jobs.found.albums.filter(named).slice(0, limit),
        songs: jobs.found.songs.filter(named).slice(0, limit),
      },
    });
    return true;
  }
  if (url.pathname === REQUESTS && method === "GET") {
    // A page at a time: the cursor is where the next page begins.
    const from = Number(url.searchParams.get("cursor") ?? 0);
    if (from > 0 && jobs.olderRequestsHeld !== null) {
      await jobs.olderRequestsHeld;
    }
    const next =
      from + Number(url.searchParams.get("limit") ?? jobs.mine.length);
    await route.fulfill({
      json: {
        requests: jobs.mine.slice(from, next),
        next_cursor: next < jobs.mine.length ? String(next) : null,
      },
    });
    return true;
  }
  if (url.pathname === REQUESTS && method === "POST") {
    const body = route.request().postDataJSON() as {
      release_group_mbid: string;
      title: string;
      artist: string;
      note: string;
    };
    jobs.writes.push(`POST ${url.pathname} ${JSON.stringify(body)}`);
    if (jobs.requestHeld !== null) await jobs.requestHeld;
    if (jobs.refuseRequest) {
      const { status, code } = jobs.refuseRequest;
      jobs.refuseRequest = null;
      await route.fulfill({ status, json: { code, message: code } });
      return true;
    }
    const made = memberRequest(
      `asked-${jobs.mine.length + 1}`,
      body.title,
      "pending",
      {
        release_group_mbid: body.release_group_mbid,
        artist: body.artist,
        note: body.note,
      },
    );
    jobs.mine = [made, ...jobs.mine];
    // The page may have given the request up while it was held.
    await route.fulfill({ status: 201, json: made }).catch(() => {});
    return true;
  }
  if (url.pathname.startsWith(`${REQUESTS}/`) && method === "DELETE") {
    jobs.writes.push(`DELETE ${url.pathname}`);
    const request = jobs.mine.find(
      (candidate) => candidate.id === url.pathname.slice(REQUESTS.length + 1),
    );
    if (!request || request.withdrawn_at !== null) {
      await route.fulfill({ status: 404, json: { code: "not_found" } });
      return true;
    }
    request.withdrawn_at = 1_700_000_500_000;
    // Nobody else asked: the job ends with the request.
    request.job.state = "cancelled";
    await route.fulfill({ status: 204 });
    return true;
  }
  return false;
}

/** Answers the routes above; `false` for any other path. */
export async function jobRoutes(route: Route, url: URL): Promise<boolean> {
  if (url.pathname === SEARCH || url.pathname.startsWith(`${SEARCH}/`)) {
    await catalogue(route, url);
    return true;
  }
  if (await memberRoutes(route, url)) return true;
  const match = LIBRARY.exec(url.pathname);
  if (!match) return false;
  const [, , resource, rest] = match;
  const method = route.request().method();
  const body: unknown =
    method === "GET" ? null : route.request().postDataJSON();
  if (method !== "GET") {
    jobs.writes.push(
      `${method} ${url.pathname}${body ? ` ${JSON.stringify(body)}` : ""}`,
    );
  }
  if (resource === "job-policies") {
    if (method === "PUT") {
      for (const sent of (body as { policies: typeof jobs.policies })
        .policies) {
        jobs.policies = [
          ...jobs.policies.filter((policy) => policy.kind !== sent.kind),
          sent,
        ];
      }
    }
    await route.fulfill({ json: jobs.policies });
    return true;
  }
  if (resource === "workers") {
    if (!rest) {
      await route.fulfill({ json: jobs.workers });
      jobs.afterWorkersRead?.();
      return true;
    }
    const worker = jobs.workers.find(
      (candidate) => candidate.worker_id === rest,
    );
    if (!worker) {
      await route.fulfill({ status: 404, json: { error: "not found" } });
      return true;
    }
    if (method === "PUT") {
      const sent = body as { capabilities: string[]; expected?: string[] };
      // Built on a reading that is no longer the grant: nothing is written.
      if (
        sent.expected &&
        [...sent.expected].sort().join() !== [...worker.granted].sort().join()
      ) {
        await route.fulfill({
          status: 412,
          json: { code: "worker_grant_moved", message: "The grant changed" },
        });
        return true;
      }
      worker.granted = [...sent.capabilities].sort();
      // In force is what is declared, granted, and the worker enabled.
      worker.in_force = worker.disabled
        ? []
        : worker.granted.filter((held) => worker.declared.includes(held));
    }
    await route.fulfill({ json: worker });
    return true;
  }
  if (!rest) {
    // Every state, or the one asked for, a page at a time: the cursor is
    // where the next page begins.
    const state = url.searchParams.get("state");
    const found = jobs.list.filter(
      (candidate) => state === null || candidate.state === state,
    );
    const from = Number(url.searchParams.get("cursor") ?? 0);
    const next = from + Number(url.searchParams.get("limit") ?? found.length);
    await route.fulfill({
      json: {
        jobs: found.slice(from, next),
        next_cursor: next < found.length ? String(next) : null,
      },
    });
    return true;
  }
  const [id, ...decision] = rest.split("/");
  const job = jobs.list.find((candidate) => candidate.id === id);
  if (!job) {
    await route.fulfill({ status: 404, json: { error: "not found" } });
    return true;
  }
  if (jobs.held !== null) await jobs.held;
  if (jobs.refuseNext !== null) {
    const status = jobs.refuseNext;
    jobs.refuseNext = null;
    // Refused because it had moved on: the next reading shows where to.
    if (jobs.movedTo !== null) {
      job.state = jobs.movedTo;
      job.updated_at += 1;
    }
    jobs.movedTo = null;
    await route.fulfill({ status, json: { error: "refused" } });
    return true;
  }
  decide(job, decision.join("/"), body);
  await route.fulfill({ json: job });
  return true;
}
