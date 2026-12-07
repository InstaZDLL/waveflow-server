// Acquisition over the server's API: search, request, approval, and what the
// page does when the deployment does not offer it or the API fails.

import { expect, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { acquisition, serveAcquisition } from "./fixtures/acquisition";
import { resetAndMockApi } from "./fixtures/api";

test.beforeEach(resetAndMockApi);
test.beforeEach(async ({ page }) => {
  await serveAcquisition(page);
});

async function searchFor(
  page: import("@playwright/test").Page,
  needle: string,
) {
  await page.goto("/search");
  await expect(page.getByRole("heading", { name: "Search" })).toBeVisible();
  await page.getByLabel("Search query").fill(needle);
  await page.getByLabel("Search query").press("Enter");
}

test("finds a release, requests it, and shows it in the admin queue", async ({
  page,
}) => {
  await searchFor(page, "björk post");

  await expect(
    page.getByRole("heading", { name: "Not in your library" }),
  ).toBeVisible();
  const card = page.locator(".release-item").filter({ hasText: "Post" });
  await expect(card).toContainText("Björk · 1995 · Album");
  await expectNoWcagViolations(page);

  await card.getByRole("button", { name: "Request: Post" }).click();
  await expect(card.getByText("Awaiting approval")).toBeVisible();

  expect(acquisition.requestBodies).toEqual([
    expect.objectContaining({
      library_id: "library-1",
      mbid: "release-post",
    }),
  ]);
  expect(acquisition.requestBodies[0].requested_quality).toBeUndefined();

  await page.goto("/admin");
  await expect(
    page.getByRole("heading", { name: "Acquisition" }),
  ).toBeVisible();
  const queued = page.locator(".acq-request").filter({ hasText: "Post" });
  await expect(queued).toContainText("Requested by listener");
  await queued.locator(".acq-actions select").selectOption("flac");
  await queued.getByRole("button", { name: "Approve" }).click();

  await expect(
    page.getByText("No request is waiting for approval."),
  ).toBeVisible();
  await page.getByText("Recent decisions").click();
  const decided = page.locator(".acq-request").filter({ hasText: "Post" });
  await expect(decided).toContainText("Acquired");
  expect(acquisition.requests[0].status).toBe("approved");
  expect(acquisition.requests[0].quality).toBe("flac");
});

test("opens a release, shows its tracklist, and requests the chosen quality", async ({
  page,
}) => {
  await searchFor(page, "björk post");
  await page.locator(".release-item .release-open").first().click();

  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("heading", { name: "Post" })).toBeVisible();
  await expect(
    dialog.getByRole("heading", { name: "Tracklist" }),
  ).toBeVisible();
  await expect(dialog.getByText("Army of Me")).toBeVisible();
  await expect(dialog.getByText("Hyperballad")).toBeVisible();
  await expectNoWcagViolations(page);

  await dialog.locator(".quality-pick select").selectOption("flac");
  await dialog.getByRole("button", { name: "Request" }).click();
  await expect(dialog.getByText("Awaiting approval")).toBeVisible();
  expect(acquisition.requestBodies[0].requested_quality).toBe("flac");
});

test("asks nothing of acquisition when the deployment does not offer it", async ({
  page,
}) => {
  acquisition.enabled = false;
  await searchFor(page, "björk post");

  await expect(page.getByText("Vespertine")).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Not in your library" }),
  ).toHaveCount(0);
  // The capability is off, so the acquisition route is never reached.
  expect(acquisition.acquisitionSearches).toEqual([]);

  await page.goto("/admin");
  await expect(page.getByRole("heading", { name: "Acquisition" })).toHaveCount(
    0,
  );
});

test("keeps the library answer when acquisition search fails", async ({
  page,
}) => {
  acquisition.failsSearch = true;
  await searchFor(page, "björk post");

  await expect(page.getByText("Vespertine")).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Not in your library" }),
  ).toHaveCount(0);
});

test("keeps the queue through a failed poll", async ({ page }) => {
  acquisition.requests = [
    {
      id: "r1",
      library_id: "library-1",
      library_name: "Music",
      requested_by: "listener",
      decided_by: null,
      release_group_mbid: "release-post",
      artist: "Björk",
      title: "Post",
      year: 1995,
      requested_quality: "source",
      quality: null,
      status: "pending",
      error_code: null,
      error_detail: null,
      progress_bytes: null,
      total_bytes: null,
      scan_id: null,
      created_at: Date.now(),
      updated_at: Date.now(),
      decided_at: null,
      started_at: null,
      completed_at: null,
    },
  ];
  await page.goto("/admin");
  const queued = page.locator(".acq-request").filter({ hasText: "Post" });
  await expect(queued).toBeVisible();

  acquisition.failsRequests = true;
  await expect(page.getByText("Reconnecting…")).toBeVisible({
    timeout: 10_000,
  });
  // The row already read stays on screen; only the next sample is late.
  await expect(queued).toBeVisible();
});
