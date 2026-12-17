// A library's albums compared with MusicBrainz (RFC-032), as its owners and
// managers reach them: the switch, the pass, the matches and their decisions.

import type { Route } from "@playwright/test";

type State = "applied" | "confident" | "pending" | "rejected" | "no_match";

export type MockMatch = {
  album_id: string;
  title: string;
  artist: string | null;
  year: number | null;
  artwork_hash: string | null;
  track_count: number;
  state: State;
  pending_reason: string | null;
  score: number | null;
  paired_tracks: number;
  named_by_files: boolean;
  release: {
    id: string;
    release_group_id: string | null;
    title: string | null;
    artist: string | null;
    track_count: number | null;
    date: string | null;
    country: string | null;
    original_release_date: string | null;
    genres: string[];
  } | null;
  filled: boolean;
  accepting: boolean;
  decided_at: number | null;
  compared_at: number;
  outdated: boolean;
};

/** The state, put back by `resetEnrichment` before every test. */
export const enrichment = {
  available: true,
  enabled: true,
  fields: ["genres", "dates", "covers", "credits"],
  autoApply: false,
  running: false,
  queued: false,
  unreachable: false,
  undecided: 0,
  /** When the latest confident album was decided, as the status says it. */
  confidentAsOf: 1_700_000_000_000,
  albums: [] as MockMatch[],
  /** The code and status the next decision is refused with, once. */
  refuseNext: null as { status: number; code: string } | null,
  /** Every write, as `METHOD path body`, so one click can be told from two. */
  writes: [] as string[],
};

export function resetEnrichment() {
  enrichment.available = true;
  enrichment.enabled = true;
  enrichment.fields = ["genres", "dates", "covers", "credits"];
  enrichment.autoApply = false;
  enrichment.running = false;
  enrichment.queued = false;
  enrichment.unreachable = false;
  enrichment.undecided = 0;
  enrichment.confidentAsOf = 1_700_000_000_000;
  enrichment.albums = [];
  enrichment.refuseNext = null;
  enrichment.writes = [];
}

/** An album sure of its release, with no year and no genre of its own. */
export function match(
  id: string,
  title: string,
  over: Partial<MockMatch> = {},
): MockMatch {
  return {
    album_id: id,
    title,
    artist: "Fixture Artist",
    year: null,
    artwork_hash: null,
    track_count: 3,
    state: "confident",
    pending_reason: null,
    score: 0.98,
    paired_tracks: 3,
    named_by_files: false,
    release: {
      id: "1b022e01-4da6-387b-8658-8678046e4cef",
      release_group_id: null,
      title: `${title} (2011 edition)`,
      artist: "Fixture Artist",
      track_count: 12,
      date: "2011-09-27",
      country: "DE",
      original_release_date: "1991-09-24",
      genres: ["Grunge"],
    },
    filled: false,
    accepting: false,
    decided_at: null,
    compared_at: 1_700_000_000_000,
    outdated: false,
    ...over,
  };
}

function status() {
  const count = (state: State) =>
    enrichment.albums.filter((album) => album.state === state).length;
  return {
    available: enrichment.available,
    enabled: enrichment.enabled,
    fields: enrichment.fields,
    auto_apply: enrichment.autoApply,
    running: enrichment.running,
    queued: enrichment.queued,
    pass_started_at: enrichment.running ? 1_700_000_000_000 : null,
    unreachable: enrichment.unreachable,
    albums: {
      total: enrichment.albums.length + enrichment.undecided,
      undecided: enrichment.undecided,
      confident_as_of: count("confident") ? enrichment.confidentAsOf : null,
      accepting: enrichment.albums.filter((album) => album.accepting).length,
      applied: count("applied"),
      confident: count("confident"),
      pending: count("pending"),
      rejected: count("rejected"),
      no_match: count("no_match"),
    },
  };
}

/** Answers the enrichment's routes; `false` for a request that is another's. */
export async function enrichmentRoutes(
  route: Route,
  url: URL,
): Promise<boolean> {
  const found = url.pathname.match(
    /^\/api\/v2\/libraries\/[^/]+\/enrichment(\/.*)?$/,
  );
  if (!found) return false;
  const rest = found[1] ?? "";
  const method = route.request().method();
  if (method !== "GET") {
    enrichment.writes.push(
      `${method} ${url.pathname} ${route.request().postData() ?? ""}`.trim(),
    );
    if (enrichment.refuseNext) {
      const { status: code, ...refusal } = enrichment.refuseNext;
      enrichment.refuseNext = null;
      await route.fulfill({ status: code, json: refusal });
      return true;
    }
  }
  if (rest === "") {
    if (method === "PATCH") {
      enrichment.enabled = route.request().postDataJSON().enabled;
      enrichment.queued = enrichment.enabled;
    }
    await route.fulfill({ json: status() });
    return true;
  }
  if (rest === "/run") {
    enrichment.queued = true;
    await route.fulfill({ status: 202 });
    return true;
  }
  if (rest === "/albums/accept-confident") {
    for (const album of enrichment.albums) {
      if (album.state === "confident") album.accepting = true;
    }
    enrichment.queued = true;
    await route.fulfill({ status: 202, json: status() });
    return true;
  }
  if (rest === "/albums") {
    const from = Number(url.searchParams.get("offset") ?? 0);
    const limit = Number(url.searchParams.get("limit") ?? 50);
    const state = url.searchParams.get("state");
    await route.fulfill({
      json: enrichment.albums
        .filter((album) => state === null || album.state === state)
        .slice(from, from + limit),
    });
    return true;
  }
  const [, , id, act] = rest.split("/");
  const album = enrichment.albums.find((one) => one.album_id === id);
  if (!album) {
    await route.fulfill({ status: 404, json: { code: "not_found" } });
    return true;
  }
  if (act === "retry") {
    enrichment.albums = enrichment.albums.filter((one) => one !== album);
    enrichment.undecided += 1;
    enrichment.queued = true;
    await route.fulfill({ status: 202 });
    return true;
  }
  album.state = act === "accept" ? "applied" : "rejected";
  album.filled = act === "accept";
  album.pending_reason = null;
  await route.fulfill({ json: album });
  return true;
}
