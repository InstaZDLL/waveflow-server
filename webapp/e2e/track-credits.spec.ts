// Who is credited on a track, in its properties: what the file says, then what
// MusicBrainz says of the recording the track was matched with (RFC-032).

import { expect, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { mock } from "./fixtures/state";

test.beforeEach(resetAndMockApi);

const properties = {
  relative_path: "Skunk Anansie/Paranoid & Sunburnt/09 Army Of Me.flac",
  full_hash: "a".repeat(64),
  created_at: Date.UTC(2026, 8, 15, 12, 0),
  album_artist: "Skunk Anansie",
  comment: null,
  musicbrainz_id: null,
  isrc: [],
  bpm: null,
  replay_gain_track_gain: null,
  replay_gain_track_peak: null,
  replay_gain_album_gain: null,
  replay_gain_album_peak: null,
};

async function openProperties(
  page: import("@playwright/test").Page,
  credits: Record<string, unknown>,
) {
  await page.route("**/api/v2/songs?*", (route) =>
    route.fulfill({ json: [mock.correctable.song] }),
  );
  await page.route("**/api/v2/tracks/song-9", (route) =>
    route.fulfill({
      json: { ...mock.correctable.song, ...properties, ...credits },
    }),
  );
  await page.goto("/songs");
  await page.locator(".songs tbody tr button.song-title").first().focus();
  await page.keyboard.press("Shift+F10");
  const menu = page.getByRole("menu", { name: "Actions for Army Of Me" });
  await menu.getByRole("menuitem", { name: "Properties" }).click();
  const panel = page.getByRole("dialog", { name: "Army Of Me" });
  await expect(panel).toBeVisible();
  return panel;
}

/**
 * Both sources under their own heading, never merged: the file's first, then
 * MusicBrainz's, a role a row and its people in the order they came. The
 * instrument sits beside the name it belongs to, and a role this client has
 * no name for is shown as the server spelled it rather than dropped.
 */
test("lists the file's credits and MusicBrainz's, each under its own heading", async ({
  page,
}) => {
  const panel = await openProperties(page, {
    contributors: [
      { role: "composer", sub_role: null, artist: { id: "a1", name: "Skin" } },
      {
        role: "performer",
        sub_role: "bass guitar",
        artist: { id: "a2", name: "Cass" },
      },
    ],
    musicbrainz_credits: [
      {
        role: "composer",
        name: "Deborah Dyer",
        detail: null,
        artist_mbid: "0f4b3b8e-8a3e-4b8c-9d7a-1a2b3c4d5e6f",
      },
      {
        role: "producer",
        name: "Sylvia Massy",
        detail: null,
        artist_mbid: null,
      },
      {
        role: "instrument",
        name: "Mark Richardson",
        detail: "drums (drum set)",
        artist_mbid: null,
      },
      {
        role: "instrument",
        name: "Ace",
        detail: "guitar",
        artist_mbid: null,
      },
      // A relationship MusicBrainz may add one day.
      { role: "whistling", name: "Somebody", detail: null, artist_mbid: null },
    ],
  });

  await expect(panel.getByRole("heading", { name: "Credits" })).toBeVisible();
  const sources = panel.locator(".property-source");
  await expect(sources).toHaveText(["From the file", "From MusicBrainz"]);

  const lists = panel.locator(".property-source + .property-list");
  await expect(lists.nth(0).locator("dt")).toHaveText([
    "Composer",
    "Performer",
  ]);
  await expect(lists.nth(0).locator("dd")).toHaveText([
    "Skin",
    "Cass bass guitar",
  ]);
  await expect(lists.nth(1).locator("dt")).toHaveText([
    "Composer",
    "Producer",
    "Instruments",
    "whistling",
  ]);
  await expect(lists.nth(1).locator("dd").nth(2).locator("li")).toHaveText([
    "Mark Richardson drums (drum set)",
    "Ace guitar",
  ]);
  await expectNoWcagViolations(page);
});

/**
 * One source alone shows alone, and a track nobody is credited on has no
 * section at all: an empty heading would be a claim that there is something
 * to look for. A server older than these credits sends none of the field.
 */
test("shows only the sources that credit somebody", async ({ page }) => {
  const panel = await openProperties(page, {
    contributors: [],
    musicbrainz_credits: [
      { role: "mix", name: "Andy Wallace", detail: null, artist_mbid: null },
    ],
  });
  await expect(panel.locator(".property-source")).toHaveText([
    "From MusicBrainz",
  ]);
  await expect(panel).toContainText("Mixing");
  await panel.getByRole("button", { name: "Close properties" }).click();

  const bare = await openProperties(page, { contributors: [] });
  await expect(bare.getByRole("heading", { name: "Tags" })).toBeVisible();
  await expect(bare.getByRole("heading", { name: "Credits" })).toHaveCount(0);
});
