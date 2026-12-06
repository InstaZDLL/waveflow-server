// The acquisition UI against a mock sidecar: search, request, approval, and
// the dashboard's curve and quality controls.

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
      artist: "Björk",
      title: "Post",
      year: 1995,
      mbid: "release-post",
      query: "björk post",
    }),
  ]);
  expect(acquisition.requestBodies[0].quality).toBeUndefined();

  await page.goto("/admin");
  await expect(
    page.getByRole("heading", { name: "Acquisition" }),
  ).toBeVisible();
  const queued = page.locator(".acq-request").filter({ hasText: "Post" });
  await expect(queued).toContainText("Requested by listener");
  await queued.getByRole("button", { name: "Approve" }).click();

  await expect(
    page.getByText("No request is waiting for approval."),
  ).toBeVisible();
  await page.getByText("Recent decisions").click();
  const decided = page.locator(".acq-request").filter({ hasText: "Post" });
  await expect(decided).toContainText("Acquired");
  expect(acquisition.requests[0].status).toBe("approved");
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
  expect(acquisition.requestBodies[0].quality).toBe("flac");
});

test("asks nothing of the sidecar when the deployment does not offer it", async ({
  page,
}) => {
  acquisition.enabled = false;
  await searchFor(page, "björk post");

  await expect(page.getByText("Vespertine")).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Not in your library" }),
  ).toHaveCount(0);
  // The capability is off, so the search never reaches the sidecar route.
  expect(acquisition.acquisitionSearches).toEqual([]);

  await page.goto("/admin");
  await expect(page.getByRole("heading", { name: "Acquisition" })).toHaveCount(
    0,
  );
});

test("keeps the library answer when the sidecar is down", async ({ page }) => {
  acquisition.failsSearch = true;
  await searchFor(page, "björk post");

  // The library's own album is still there; only the indexer section is gone.
  await expect(page.getByText("Vespertine")).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "Not in your library" }),
  ).toHaveCount(0);
});

test("shows the transfer curve and changes the acquisition quality", async ({
  page,
}) => {
  await page.goto("/admin");
  await expect(
    page.getByRole("heading", { name: "Acquisition" }),
  ).toBeVisible();

  // Two samples make a curve; the caption names both series and the peak.
  await expect(page.locator(".acq-chart")).toBeVisible();
  await expect(page.locator(".acq-chart")).toContainText("Download");
  await expect(page.locator(".acq-chart")).toContainText("Upload");
  await expect(page.locator(".acq-chart")).toContainText("Peak");

  await expectNoWcagViolations(page);
  await page.locator(".acq-quality select").selectOption("flac");
  await expect.poll(() => acquisition.qualityWrites).toEqual(["flac"]);
});

test("keeps the curve it has through a failed poll", async ({ page }) => {
  await page.goto("/admin");
  await expect(page.locator(".acq-chart")).toBeVisible();

  acquisition.failsStats = true;
  await expect(page.getByText("Reconnecting…")).toBeVisible({
    timeout: 10_000,
  });
  // The last curve stays on screen; the notice says the next sample is late.
  await expect(page.locator(".acq-chart")).toBeVisible();
  await expect(page.locator(".acq-chart polyline")).toHaveCount(2);
});
