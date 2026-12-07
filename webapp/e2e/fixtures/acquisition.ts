// The acquisition API over `/api/v2`: search, release details, the queue and
// the worker's absence. The sidecar itself is not part of the client's path.

import type { Page } from "@playwright/test";

import { albums } from "./catalogue";

export type MockRelease = {
  mbid: string;
  title: string;
  artist: string;
  year: number | null;
  kind: string | null;
  cover_url: string;
};

type Quality = "source" | "flac" | "mp3-320" | "opus-160";

export type MockRequest = {
  id: string;
  library_id: string;
  library_name: string;
  requested_by: string;
  decided_by: string | null;
  release_group_mbid: string | null;
  artist: string;
  title: string;
  year: number | null;
  requested_quality: Quality;
  quality: Quality | null;
  status: string;
  error_code: string | null;
  error_detail: string | null;
  progress_bytes: number | null;
  total_bytes: number | null;
  scan_id: string | null;
  created_at: number;
  updated_at: number;
  decided_at: number | null;
  started_at: number | null;
  completed_at: number | null;
};

const release: MockRelease = {
  mbid: "release-post",
  title: "Post",
  artist: "Björk",
  year: 1995,
  kind: "Album",
  cover_url:
    "/api/v2/acquisition/releases/release-post/cover?expires=1&signature=mock",
};

const releaseDetail = {
  mbid: release.mbid,
  title: release.title,
  artist: release.artist,
  year: release.year,
  kind: release.kind,
  cover_url: release.cover_url,
  tracks: [
    { position: 1, title: "Army of Me", length_ms: 228_000 },
    { position: 2, title: "Hyperballad", length_ms: 321_000 },
  ],
};

/** Everything the mock server keeps between requests. */
export const acquisition = {
  enabled: true,
  currentUser: "listener",
  releases: [release] as MockRelease[],
  libraryAlbums: [albums[1]] as typeof albums,
  requests: [] as MockRequest[],
  quality: {
    default_quality: "source" as Quality,
    quality_locked: false,
    enabled: true,
    profiles: ["source", "flac", "mp3-320", "opus-160"] as Quality[],
  },
  /** What the spec asserts about the calls the page made. */
  /** Library searches, which run whether or not acquisition is offered. */
  searches: [] as string[],
  /** Acquisition searches, which must not run when the capability is off. */
  acquisitionSearches: [] as string[],
  requestBodies: [] as Array<Record<string, unknown>>,
  qualityWrites: [] as string[],
  failsSearch: false,
  failsRequests: false,
};

function reset() {
  acquisition.enabled = true;
  acquisition.currentUser = "listener";
  acquisition.releases = [release];
  acquisition.libraryAlbums = [albums[1]];
  acquisition.requests = [];
  acquisition.quality = {
    default_quality: "source",
    quality_locked: false,
    enabled: true,
    profiles: ["source", "flac", "mp3-320", "opus-160"],
  };
  acquisition.searches = [];
  acquisition.acquisitionSearches = [];
  acquisition.requestBodies = [];
  acquisition.qualityWrites = [];
  acquisition.failsSearch = false;
  acquisition.failsRequests = false;
}

const json = (body: unknown, status = 200) => ({ status, json: body });

function requestFrom(body: Record<string, unknown>): MockRequest {
  const now = Date.now();
  return {
    id: `r${acquisition.requests.length + 1}`,
    library_id: String(body.library_id),
    library_name: "Music",
    requested_by: acquisition.currentUser,
    decided_by: null,
    release_group_mbid: (body.mbid as string | null) ?? null,
    artist: release.artist,
    title: release.title,
    year: release.year,
    requested_quality: (body.requested_quality as Quality) ?? "source",
    quality: null,
    status: "pending",
    error_code: null,
    error_detail: null,
    progress_bytes: null,
    total_bytes: null,
    scan_id: null,
    created_at: now,
    updated_at: now,
    decided_at: null,
    started_at: null,
    completed_at: null,
  };
}

/**
 * Resets the mock's state and installs its routes over the page's.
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

  await page.route("**/api/v2/acquisition/**", async (route) => {
    const url = new URL(route.request().url());
    const method = route.request().method();
    const path = url.pathname;

    if (path === "/api/v2/acquisition/search") {
      acquisition.acquisitionSearches.push(url.searchParams.get("q") ?? "");
      if (acquisition.failsSearch) {
        await route.fulfill({ status: 502, body: "bad gateway" });
        return;
      }
      await route.fulfill(json(acquisition.releases));
      return;
    }

    if (path === `/api/v2/acquisition/releases/${release.mbid}`) {
      await route.fulfill(json(releaseDetail));
      return;
    }

    if (path === `/api/v2/acquisition/releases/${release.mbid}/cover`) {
      await route.fulfill({ status: 404, body: "" });
      return;
    }

    if (path === "/api/v2/acquisition/settings") {
      await route.fulfill(json(acquisition.quality));
      return;
    }

    if (path === "/api/v2/acquisition/requests") {
      if (method === "POST") {
        const body = route.request().postDataJSON() as Record<string, unknown>;
        acquisition.requestBodies.push(body);
        const created = requestFrom(body);
        acquisition.requests = [created, ...acquisition.requests];
        await route.fulfill(json(created, 201));
        return;
      }
      if (acquisition.failsRequests) {
        await route.fulfill({ status: 502, body: "bad gateway" });
        return;
      }
      const status = url.searchParams.get("status");
      const requests = status
        ? acquisition.requests.filter((request) => request.status === status)
        : acquisition.requests;
      await route.fulfill(json({ total: requests.length, requests }));
      return;
    }

    if (path.startsWith("/api/v2/acquisition/requests/")) {
      const [, , , , , id, action] = path.split("/");
      const found = acquisition.requests.find((request) => request.id === id);
      if (!found) {
        await route.fulfill({ status: 404, body: "" });
        return;
      }
      if (method === "POST" && action === "approve") {
        const body = route.request().postDataJSON() as { quality?: Quality };
        found.status = "approved";
        found.decided_by = acquisition.currentUser;
        found.quality = body.quality ?? found.requested_quality;
        found.decided_at = Date.now();
        await route.fulfill(json(found));
        return;
      }
      if (method === "POST" && action === "refuse") {
        found.status = "refused";
        found.decided_by = acquisition.currentUser;
        found.decided_at = Date.now();
        await route.fulfill(json(found));
        return;
      }
      if (method === "POST" && action === "cancel") {
        found.status = "cancelled";
        await route.fulfill({ status: 204, body: "" });
        return;
      }
      await route.fulfill(json(found));
      return;
    }

    await route.fulfill({ status: 404, body: "" });
  });
}
