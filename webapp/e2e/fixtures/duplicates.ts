// A library's duplicates and the versions of a track, as they are served.

import type { Page } from "@playwright/test";

import { song } from "./catalogue";

/** One version, as `TrackVersion` is sent: a song and what its file is. */
const version = (
  index: number,
  title: string,
  more: {
    relative_path: string;
    received: boolean;
    pinned?: boolean;
    version_of?: string | null;
    version_count?: number;
    quality?: Record<string, unknown>;
  },
) => ({
  ...song(index, title, 0, false),
  version_of: null as string | null,
  version_count: 2,
  pinned: false,
  quality: {
    verdict: "consistent",
    cutoff_hz: null,
    wall_db: 4.1,
    nyquist_hz: 22_050,
    effective_bits: 16,
    analyzed_at: 1_700_000_000_000,
  },
  ...more,
});

/**
 * The duplicates page (RFC-036 decision 8), as the server answers it: one
 * group whose standing version sits on disk and whose other was received,
 * the pin, what a deletion would take, and the deletion. Held here so a test
 * can watch what the page asks for and writes, and say what the server
 * answers next.
 */
export async function serveDuplicates(page: Page) {
  const state = {
    /** Every write, as `METHOD path`. */
    writes: [] as string[],
    previews: 0,
    removal: {
      favorites: 2,
      ratings: 1,
      playlist_entries: 3,
      last_version: false,
      upload_sessions: 0,
      expired_upload_sessions: 0,
      publishing: false,
    },
    /** What the deletion answers: a status, and the body of a `200`. */
    deletion: {
      status: 200,
      // One favourite more than the preview read: set in between.
      body: {
        favorites: 3,
        ratings: 1,
        playlist_entries: 3,
        file_removed: true,
        removal_pending: false,
      },
    },
    versions: [
      version(41, "Hidden Place", {
        relative_path: "Björk/Vespertine/01 Hidden Place.flac",
        received: false,
      }),
      version(42, "Hidden Place", {
        relative_path:
          ".waveflow-managed/0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a.flac",
        received: true,
        version_of: "song-41",
        quality: {
          verdict: "lossy_source",
          cutoff_hz: 16_390,
          wall_db: 41.2,
          nyquist_hz: 22_050,
          effective_bits: 16,
          analyzed_at: 1_700_000_000_000,
        },
      }),
    ],
  };
  await page.route("**/api/v2/libraries/library-1/duplicates?*", (route) =>
    route.fulfill({
      json: {
        total: state.versions.length > 1 ? 1 : 0,
        groups:
          state.versions.length > 1
            ? [{ exact: false, versions: state.versions }]
            : [],
      },
    }),
  );
  await page.route("**/api/v2/tracks/*/versions", (route) =>
    route.fulfill({ json: state.versions }),
  );
  await page.route("**/api/v2/tracks/*/preferred", (route) => {
    const request = route.request();
    const id = new URL(request.url()).pathname.split("/")[4];
    state.writes.push(`${request.method()} ${id}`);
    // As the server does: the pinned version stands and the others point at
    // it; without a pin the rules choose again, here the file on disk.
    const pinned = request.method() === "PUT";
    const standing = pinned ? id : "song-41";
    state.versions = state.versions
      .map((entry) => ({
        ...entry,
        pinned: pinned && entry.id === id,
        version_of: entry.id === standing ? null : (standing ?? null),
      }))
      .sort(
        (left, right) =>
          Number(right.version_of === null) - Number(left.version_of === null),
      );
    return route.fulfill({ json: state.versions });
  });
  await page.route("**/api/v2/tracks/*/file/removal", (route) => {
    state.previews += 1;
    const id = new URL(route.request().url()).pathname.split("/")[4];
    // As the server does: a track that is gone has nothing to say.
    if (!state.versions.some((entry) => entry.id === id)) {
      return route.fulfill({
        status: 404,
        json: { error: { code: "not_found", message: "not found" } },
      });
    }
    return route.fulfill({ json: state.removal });
  });
  await page.route("**/api/v2/tracks/*/file", (route) => {
    const request = route.request();
    const id = new URL(request.url()).pathname.split("/")[4];
    state.writes.push(`${request.method()} ${id}`);
    if (state.deletion.status !== 200) {
      return route.fulfill({
        status: state.deletion.status,
        json: { error: { code: "conflict", message: "refused" } },
      });
    }
    state.versions = state.versions.filter((entry) => entry.id !== id);
    return route.fulfill({ json: state.deletion.body });
  });
  return state;
}
