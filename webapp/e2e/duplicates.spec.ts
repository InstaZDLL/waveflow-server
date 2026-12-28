// A library's duplicates, the pin and the deletion of a received file
// (RFC-036 decisions 6 and 8).

import { expect, test } from "@playwright/test";

import {
  chooseLightTheme,
  expectNoWcagViolations,
} from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { library } from "./fixtures/catalogue";
import { serveDuplicates } from "./fixtures/duplicates";
import { mock } from "./fixtures/state";

test.beforeEach(resetAndMockApi);

test("lists a track's versions and pins the one to show", async ({ page }) => {
  const state = await serveDuplicates(page);
  await page.goto("/maintenance/duplicates");
  await expect(
    page.getByRole("heading", { name: "Duplicates", exact: true }),
  ).toBeVisible();
  await expect(page.getByText("1 track with several versions")).toBeVisible();

  const group = page.getByRole("region", { name: "Hidden Place" });
  const rows = group.locator(".version-list > li");
  await expect(rows).toHaveCount(2);
  await expect(rows.first()).toContainText("Björk/Vespertine/01 Hidden Place");
  await expect(rows.first()).toContainText("Shown · On disk");
  await expect(rows.nth(1)).toContainText("Received");
  // What each file's audio was measured to be tells two FLACs apart.
  await expect(rows.first()).toContainText("No sign of a lossy source");
  await expect(rows.nth(1)).toContainText("Probably from a lossy file");
  await expectNoWcagViolations(page);

  await group
    .getByRole("button", {
      name: "Show this one: .waveflow-managed/0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a.flac",
    })
    .click();
  // The pinned one now stands for the group, and comes first.
  await expect(rows.first()).toContainText("Shown · Pinned · Received");
  await expect(rows.nth(1)).not.toContainText("Shown");
  // The group was not drawn afresh: the button pressed kept the focus, now
  // under the name of what it does next.
  await expect(
    group.getByRole("button", { name: /^Unpin: \.waveflow-managed/ }),
  ).toBeFocused();
  expect(state.writes).toEqual(["PUT song-42"]);

  await group
    .getByRole("button", {
      name: "Unpin: .waveflow-managed/0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a.flac",
    })
    .click();
  // The rules choose again: the file on disk stands, and it alone.
  await expect(rows.first()).toContainText("Shown · On disk");
  await expect(rows.nth(1)).not.toContainText("Shown");
  await expect(group).not.toContainText("Pinned");
  expect(state.writes).toEqual(["PUT song-42", "DELETE song-42"]);
});

test("says what a deletion takes before deleting a received file", async ({
  page,
}) => {
  const state = await serveDuplicates(page);
  await page.goto("/maintenance/duplicates");
  const group = page.getByRole("region", { name: "Hidden Place" });
  // Only the file the server received can go: the one on disk has no button.
  await expect(
    group.getByRole("button", { name: /^Delete file:/ }),
  ).toHaveCount(1);
  await group
    .getByRole("button", {
      name: "Delete file: .waveflow-managed/0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a.flac",
    })
    .click();

  const dialog = page.getByRole("dialog", { name: "Delete this file?" });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText(
    "2 favourites, 1 rating, and 3 playlist entries",
  );
  expect(state.writes).toEqual([]);
  expect(state.previews).toBe(1);
  await expectNoWcagViolations(page);

  await dialog.getByRole("button", { name: "Delete", exact: true }).click();
  // The counts the deletion took, not the ones the dialog had read.
  await expect(
    page.getByText(
      "Deleted. Taken with it: 3 favourites, 1 rating, and 3 playlist entries.",
    ),
  ).toBeVisible();
  expect(state.writes).toEqual(["DELETE song-42"]);
  // The dialog went with the answer, before anything was read again: it
  // never asked what deleting a track that is gone would take.
  await expect(dialog).toHaveCount(0);
  await expect(page.locator(".duplicates-page").getByRole("alert")).toHaveCount(
    0,
  );
  expect(state.previews).toBe(1);
  // One version left: the track is no longer a duplicate.
  await expect(page.getByText("No track has several versions.")).toBeVisible();
});

test("closes the deletion while an upload of the same file is in progress", async ({
  page,
}) => {
  const state = await serveDuplicates(page);
  state.removal.upload_sessions = 1;
  await page.goto("/maintenance/duplicates");
  await page.getByRole("button", { name: /^Delete file:/ }).click();
  const dialog = page.getByRole("dialog", { name: "Delete this file?" });
  await expect(
    dialog.getByText("An upload of the same file is in progress."),
  ).toBeVisible();
  await expect(
    dialog.getByRole("button", { name: "Delete", exact: true }),
  ).toBeDisabled();
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
  expect(state.writes).toEqual([]);
});

test("says so when the server refuses the deletion", async ({ page }) => {
  const state = await serveDuplicates(page);
  state.deletion.status = 409;
  await page.goto("/maintenance/duplicates");
  await page.getByRole("button", { name: /^Delete file:/ }).click();
  await page
    .getByRole("dialog", { name: "Delete this file?" })
    .getByRole("button", { name: "Delete", exact: true })
    .click();
  // The page's own alert: the player bar may hold one of its own.
  await expect(
    page.locator(".duplicates-page").getByRole("alert"),
  ).toContainText("Not deleted");
  // Nothing went: the group still shows both versions.
  await expect(page.locator(".version-list > li")).toHaveCount(2);
});

test("tells a deleted track from a file the disk has not let go of", async ({
  page,
}) => {
  const state = await serveDuplicates(page);
  state.deletion.body.file_removed = false;
  state.deletion.body.removal_pending = true;
  await page.goto("/maintenance/duplicates");
  await page.getByRole("button", { name: /^Delete file:/ }).click();
  await page
    .getByRole("dialog", { name: "Delete this file?" })
    .getByRole("button", { name: "Delete", exact: true })
    .click();
  await expect(
    page.getByText("The disk has not let go of the file yet", { exact: false }),
  ).toBeVisible();
});

test("keeps the duplicates from a listener", async ({ page }) => {
  mock.libraries = [
    { ...library("library-1", "Ma musique"), role: "listener" },
  ];
  await serveDuplicates(page);
  await page.goto("/maintenance/duplicates");
  await expect(
    page.getByText(
      "Only the owners and managers of a library see its duplicates.",
    ),
  ).toBeVisible();
  await expect(page.locator(".version-list")).toHaveCount(0);
});

test("marks a track that has versions and lists them in its properties", async ({
  page,
}) => {
  const state = await serveDuplicates(page);
  const standing = { ...mock.correctable.song, version_count: 2 };
  await page.route("**/api/v2/songs?*", (route) =>
    route.fulfill({ json: [standing] }),
  );
  await page.route("**/api/v2/tracks/song-9", (route) =>
    route.fulfill({
      json: { ...standing, relative_path: "Björk/Post/09 Army Of Me.flac" },
    }),
  );
  await page.goto("/songs");
  const row = page.locator(".songs tbody tr").first();
  await expect(row.locator(".version-mark")).toHaveText("2 versions");
  await row.locator("button.song-title").focus();
  await page.keyboard.press("Shift+F10");
  await page.getByRole("menuitem", { name: "Properties" }).click();
  const dialog = page.getByRole("dialog", { name: "Army Of Me" });
  await expect(dialog.locator(".version-list > li")).toHaveCount(2);
  await dialog
    .getByRole("button", {
      name: "Show this one: .waveflow-managed/0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a0f3a.flac",
    })
    .click();
  await expect(dialog.locator(".version-list > li").first()).toContainText(
    "Pinned",
  );
  expect(state.writes).toEqual(["PUT song-42"]);
});

test("keeps the duplicates page readable in the light", async ({ page }) => {
  await serveDuplicates(page);
  await chooseLightTheme(page);
  await page.goto("/maintenance/duplicates");
  await expect(page.locator(".version-list > li")).toHaveCount(2);
  await expectNoWcagViolations(page);
});
