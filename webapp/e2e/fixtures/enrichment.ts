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

type ArtistState = "pending" | "accepted" | "rejected" | "no_match";

export type MockArtist = {
  artist_id: string;
  name: string;
  state: ArtistState;
  candidate: {
    id: string;
    name: string;
    disambiguation: string | null;
    kind: string | null;
    country: string | null;
    area: string | null;
    begin_date: string | null;
    end_date: string | null;
    genres: string[];
  } | null;
  album_evidence: number;
  named_by_files: boolean;
  score: number | null;
  compared_at: number;
  updated_at: number;
  decided_at: number | null;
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
  artists: [] as MockArtist[],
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
  enrichment.artists = [];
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

/** An artist found by name alone, with what tells it from its namesakes. */
export function artistMatch(
  id: string,
  name: string,
  over: Partial<MockArtist> = {},
): MockArtist {
  return {
    artist_id: id,
    name,
    state: "pending",
    candidate: {
      id: "5b11f4ce-a62d-471e-81fc-a69a8278c7da",
      name,
      disambiguation: "90s US grunge band",
      kind: "Group",
      country: "US",
      area: "Aberdeen",
      begin_date: "1987",
      end_date: "1994-04-05",
      genres: ["Grunge", "Alternative Rock"],
    },
    album_evidence: 0,
    named_by_files: false,
    score: 0.9,
    compared_at: 1_700_000_000_000,
    updated_at: 1_700_000_000_000,
    decided_at: null,
    ...over,
  };
}

/** The artists accepting together takes: waiting, and vouched for. */
const credited = () =>
  enrichment.artists.filter(
    (artist) => artist.state === "pending" && artist.album_evidence > 0,
  );

/** What names them: the server's is a digest, and this is as good here. */
const creditedToken = () =>
  credited().length
    ? credited()
        .map((artist) => `${artist.artist_id}@${artist.updated_at}`)
        .join(",")
    : null;

function status() {
  const count = (state: State) =>
    enrichment.albums.filter((album) => album.state === state).length;
  const artists = (state: ArtistState) =>
    enrichment.artists.filter((artist) => artist.state === state).length;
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
    artists: {
      total: enrichment.artists.length,
      undecided: 0,
      pending: artists("pending"),
      credited: credited().length,
      credited_token: creditedToken(),
      accepted: artists("accepted"),
      rejected: artists("rejected"),
      no_match: artists("no_match"),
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
  if (rest === "/artists") {
    const from = Number(url.searchParams.get("offset") ?? 0);
    const limit = Number(url.searchParams.get("limit") ?? 50);
    const state = url.searchParams.get("state");
    await route.fulfill({
      json: enrichment.artists
        .filter((artist) => state === null || artist.state === state)
        .slice(from, from + limit),
    });
    return true;
  }
  if (rest === "/artists/accept-credited") {
    // Those that were counted, as the server does, or nobody.
    if (route.request().postDataJSON().token !== creditedToken()) {
      await route.fulfill({ status: 409, json: { code: "enrichment_moved" } });
      return true;
    }
    for (const artist of credited()) artist.state = "accepted";
    await route.fulfill({ json: status() });
    return true;
  }
  if (rest.startsWith("/artists/")) {
    const [, , id, act] = rest.split("/");
    const artist = enrichment.artists.find((one) => one.artist_id === id);
    if (!artist) {
      await route.fulfill({ status: 404, json: { code: "not_found" } });
      return true;
    }
    if (act === "retry") {
      // The row that was read, or nothing: a decision taken since stands.
      const read = route.request().postDataJSON();
      if (
        read.state !== artist.state ||
        (read.musicbrainz_id ?? null) !== (artist.candidate?.id ?? null) ||
        read.updated_at !== artist.updated_at
      ) {
        await route.fulfill({
          status: 409,
          json: { code: "enrichment_moved" },
        });
        return true;
      }
      enrichment.artists = enrichment.artists.filter((one) => one !== artist);
      enrichment.queued = true;
      await route.fulfill({ status: 202 });
      return true;
    }
    artist.state = act === "accept" ? "accepted" : "rejected";
    await route.fulfill({ json: artist });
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
