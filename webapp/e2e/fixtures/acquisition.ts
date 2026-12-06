// The acquisition sidecar, as the web client sees it: search, release details,
// the request queue, and the admin dashboard's samples and quality.

import type { Page } from "@playwright/test";

import { albums } from "./catalogue";

export type MockRelease = {
  mbid: string;
  title: string;
  artist: string;
  year: number | null;
  kind: string | null;
};

export type MockRequest = {
  id: string;
  artist: string;
  title: string;
  year: number | null;
  mbid: string | null;
  user: string | null;
  status: string;
  created_at: number;
  decided_by: string | null;
  quality: string | null;
};

const release: MockRelease = {
  mbid: "release-post",
  title: "Post",
  artist: "Björk",
  year: 1995,
  kind: "Album",
};

const releaseDetail = {
  ...release,
  tracks: [
    { position: 1, title: "Army of Me", length_ms: 228_000 },
    { position: 2, title: "Hyperballad", length_ms: 321_000 },
  ],
};

/** Everything the mock sidecar keeps between requests. */
export const acquisition = {
  /** Whether `/api/v2/capabilities` says the sidecar is deployed. */
  enabled: true,
  /** The account the mock bearer resolves to, as the sidecar would. */
  currentUser: "listener",
  releases: [release] as MockRelease[],
  /** What the library search answers; only the sidecar is ever taken away. */
  libraryAlbums: [albums[1]] as typeof albums,
  requests: [] as MockRequest[],
  quality: {
    declared: "opus-160",
    active: "opus-160",
    locked: false,
    profiles: ["source", "flac", "mp3-320", "opus-160"],
  },
  /** One point is not a curve; the dashboard needs two. */
  stats: [
    {
      t: Date.now() - 2_000,
      down_bps: 1_024_000,
      up_bps: 20_480,
      active: 1,
      queued: 0,
      down_bytes: 4_096_000,
      up_bytes: 81_920,
    },
    {
      t: Date.now() - 1_000,
      down_bps: 2_048_000,
      up_bps: 40_960,
      active: 2,
      queued: 1,
      down_bytes: 8_192_000,
      up_bytes: 163_840,
    },
  ],
  /** What the spec asserts about the calls the page made. */
  /** Library searches, which run whether or not the sidecar is deployed. */
  searches: [] as string[],
  /** Sidecar searches, which must not run when the capability is off. */
  acquisitionSearches: [] as string[],
  requestBodies: [] as Array<Record<string, unknown>>,
  qualityWrites: [] as string[],
  failsSearch: false,
  failsStats: false,
};

function reset() {
  acquisition.enabled = true;
  acquisition.currentUser = "listener";
  acquisition.releases = [release];
  acquisition.libraryAlbums = [albums[1]];
  acquisition.requests = [];
  acquisition.quality = {
    declared: "opus-160",
    active: "opus-160",
    locked: false,
    profiles: ["source", "flac", "mp3-320", "opus-160"],
  };
  acquisition.searches = [];
  acquisition.acquisitionSearches = [];
  acquisition.requestBodies = [];
  acquisition.qualityWrites = [];
  acquisition.failsSearch = false;
  acquisition.failsStats = false;
}

const json = (body: unknown, status = 200) => ({ status, json: body });

/**
 * Resets the sidecar's state and installs its routes over the page's.
 *
 * Call it after `resetAndMockApi`: Playwright checks the most recently added
 * route first, and the library search has to answer from this fixture rather
 * than from the generic `/api/v2` 404.
 */
export async function serveAcquisition(page: Page) {
  reset();

  await page.route("**/api/v2/capabilities", async (route) => {
    await route.fulfill(json({ acquisition: acquisition.enabled }));
  });

  await page.route("**/api/v2/search**", async (route) => {
    const url = new URL(route.request().url());
    acquisition.searches.push(url.searchParams.get("q") ?? "");
    await route.fulfill(
      json({ artists: [], albums: acquisition.libraryAlbums, songs: [] }),
    );
  });

  await page.route("**/acquire/**", async (route) => {
    const url = new URL(route.request().url());
    const method = route.request().method();
    const path = url.pathname;

    if (path === "/acquire/search") {
      acquisition.acquisitionSearches.push(url.searchParams.get("q") ?? "");
      if (acquisition.failsSearch) {
        await route.fulfill({ status: 502, body: "bad gateway" });
        return;
      }
      await route.fulfill(json(acquisition.releases));
      return;
    }

    if (path === "/acquire/release") {
      const mbid = url.searchParams.get("mbid");
      if (mbid !== release.mbid) {
        await route.fulfill({ status: 404, body: "" });
        return;
      }
      await route.fulfill(json(releaseDetail));
      return;
    }

    if (path === "/acquire/cover") {
      // The card falls back to the title's initial, which the spec checks.
      await route.fulfill({ status: 404, body: "" });
      return;
    }

    if (path === "/acquire/requests" && method === "GET") {
      // The bearer names the account; there is no user parameter to answer.
      await route.fulfill(
        json({
          requests: acquisition.requests.filter(
            (request) => request.user === acquisition.currentUser,
          ),
        }),
      );
      return;
    }

    if (path === "/acquire/request" && method === "POST") {
      const body = route.request().postDataJSON() as Record<string, unknown>;
      acquisition.requestBodies.push(body);
      const created: MockRequest = {
        id: `r${acquisition.requests.length + 1}`,
        artist: String(body.artist),
        title: String(body.title),
        year: (body.year as number | null) ?? null,
        mbid: (body.mbid as string | null) ?? null,
        user: acquisition.currentUser,
        status: "pending",
        created_at: Date.now(),
        decided_by: null,
        quality: (body.quality as string | null) ?? null,
      };
      acquisition.requests = [created, ...acquisition.requests];
      await route.fulfill(json({ status: "pending", id: created.id }));
      return;
    }

    if (path === "/acquire/admin/stats") {
      if (acquisition.failsStats) {
        await route.fulfill({ status: 502, body: "bad gateway" });
        return;
      }
      await route.fulfill(json({ history: acquisition.stats }));
      return;
    }

    if (path === "/acquire/admin/requests" && method === "GET") {
      await route.fulfill(json({ requests: acquisition.requests }));
      return;
    }

    if (path.startsWith("/acquire/admin/requests/")) {
      const [, , , , id, action] = path.split("/");
      acquisition.requests = acquisition.requests.map((request) =>
        request.id === id
          ? {
              ...request,
              status: action === "approve" ? "approved" : "refused",
              decided_by: "listener",
            }
          : request,
      );
      await route.fulfill(
        json({ status: action === "approve" ? "approved" : "refused" }),
      );
      return;
    }

    if (path === "/acquire/admin/quality") {
      if (method === "POST") {
        const body = route.request().postDataJSON() as { quality: string };
        acquisition.qualityWrites.push(body.quality);
        acquisition.quality.active = body.quality;
        await route.fulfill({ status: 204, body: "" });
        return;
      }
      await route.fulfill(json(acquisition.quality));
      return;
    }

    await route.fulfill({ status: 404, body: "" });
  });
}
