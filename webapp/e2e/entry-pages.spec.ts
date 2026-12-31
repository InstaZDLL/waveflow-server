// The pages outside the signed-in shell, as they are drawn: sign-in, a share
// link, an address that leads nowhere, and the scene behind them.

import { expect, type Page, test } from "@playwright/test";

import {
  chooseLightTheme,
  expectNoWcagViolations,
  lowestContrast,
} from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { song } from "./fixtures/catalogue";

test.beforeEach(resetAndMockApi);

/** A share of two tracks, each with its own cover, under a long name. */
const LONG_NAME =
  "Everything we played on the way to the coast, and all of it again on the way back";

async function sharedTracks(page: Page) {
  await page.route("**/share/wfs_entry", async (route) => {
    if (route.request().resourceType() === "document") {
      await route.fallback();
      return;
    }
    await route.fulfill({
      json: {
        id: "share-1",
        description: LONG_NAME,
        expiresAt: null,
        visitCount: 1,
        tracks: [1, 2].map((index) => ({
          ...song(index, `Track ${index}`, 5, true),
          streamUrl: `/share/wfs_entry/tracks/song-${index}/stream?visit=p`,
          coverUrl: `/share/wfs_entry/tracks/song-${index}/cover?visit=p`,
        })),
      },
    });
  });
  // The first cover is gone; the second is a plain square.
  await page.route("**/share/wfs_entry/tracks/*/cover?*", (route) =>
    route.request().url().includes("song-1/")
      ? route.fulfill({ status: 404, body: "" })
      : route.fulfill({
          contentType: "image/svg+xml",
          body: '<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9"><rect width="9" height="9" fill="#a33"/></svg>',
        }),
  );
}

const PAGES: Array<[name: string, address: string, ready: string]> = [
  ["sign-in", "/login", "Welcome back"],
  ["a dead share link", "/share/wfs_gone", "This link opens nothing"],
  ["a share", "/share/wfs_entry", LONG_NAME],
  ["the offline page", "/offline", "Kept for offline"],
  ["an unknown address", "/nowhere", "This room is silent"],
  ["an invalid consent", "/authorize", "Authorisation"],
];

for (const light of [false, true]) {
  test(`every page outside the shell reads in the ${light ? "light" : "dark"} theme`, async ({
    page,
  }) => {
    test.slow();
    if (light) await chooseLightTheme(page);
    await sharedTracks(page);
    await page.route("**/share/wfs_gone", (route) =>
      route.request().resourceType() === "document"
        ? route.fallback()
        : route.fulfill({ status: 404, json: { error: "not_found" } }),
    );
    for (const [name, address, ready] of PAGES) {
      await page.goto(address);
      await expect(
        page.getByRole("heading", { name: ready, exact: true }),
        name,
      ).toBeVisible();
      await expectNoWcagViolations(page);
    }
  });
}

/**
 * axe reads no colour behind a picture or a gradient, so what is written on
 * the night is measured against the pixels it lies on. The swells are stilled
 * first: they pass under the text, and the measure must be of one picture.
 */
test("what is written on the scene reads against it", async ({
  page,
}, testInfo) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await sharedTracks(page);
  await page.goto("/share/wfs_entry");
  const title = page.getByRole("heading", { name: LONG_NAME });
  await expect(title).toBeVisible();
  await expect(page.locator("img.entry-sleeve")).toHaveAttribute(
    "src",
    /song-2/,
  );
  // At every width the head is laid out for, a tablet's and a page zoomed to
  // twice its size among them: the moon must stay clear of a long name.
  for (const width of [360, 520, 640, 768, 1024, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    expect(
      await lowestContrast(page, title),
      `at ${width} px`,
    ).toBeGreaterThanOrEqual(4.5);
  }
  if (testInfo.project.name !== "desktop") return;
  await page.goto("/login");
  const story = page.locator(".login-story > *");
  await expect(story).toHaveCount(3);
  for (const line of await story.all()) {
    expect(await lowestContrast(page, line)).toBeGreaterThanOrEqual(4.5);
  }
});

test("the way back from the offline page shows its focus on the scene", async ({
  page,
}) => {
  // In a light theme the accent is a dark stop, and its ring would sink.
  await chooseLightTheme(page);
  await page.goto("/offline");
  const back = page.getByRole("link", { name: "Back to the library" });
  await page.keyboard.press("Tab");
  await expect(back).toBeFocused();
  const ink = await page
    .getByRole("heading", { level: 1 })
    .evaluate((title) => getComputedStyle(title).color);
  await expect(back).toHaveCSS("outline-color", ink);
});

test("the scene moves only where something plays, and never against the reader's wish", async ({
  page,
}) => {
  const moving = () =>
    page
      .locator(".entry-swells")
      .evaluate(
        (swells) =>
          swells
            .getAnimations({ subtree: true })
            .filter((animation) => animation.playState === "running").length,
      );
  await page.goto("/login");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  expect(await moving()).toBe(3);
  await page.goto("/nowhere");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  expect(await moving()).toBe(0);
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto("/login");
  await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
  expect(await moving()).toBe(0);
});

test("the whole sign-in form is in view without a scroll", async ({ page }) => {
  await page.goto("/login");
  await expect(page.getByRole("button", { name: "Sign in" })).toBeInViewport({
    ratio: 1,
  });
  await expect(page.getByLabel("Username")).toBeInViewport({ ratio: 1 });
});

/**
 * The offline page opens with no server to ask, and a browser that never drew
 * the logo online has no copy of it: the name is written rather than a broken
 * image shown.
 */
test("writes the name where the logo will not load", async ({ page }) => {
  await page.route("**/brand/waveflow-logo-horizontal-*.svg", (route) =>
    route.abort(),
  );
  await page.goto("/offline");
  await expect(
    page.getByRole("heading", { name: "Kept for offline" }),
  ).toBeVisible();
  await expect(page.locator(".entry-brand")).toHaveText("WaveFlow", {
    useInnerText: true,
  });
  await expect(page.locator(".entry-brand img")).toHaveCount(0);
});

test("a logo that loads stays when the other theme's will not", async ({
  page,
}) => {
  // The suite runs in the dark theme, which hides the light background's file.
  await page.route("**/brand/waveflow-logo-horizontal-color.svg", (route) =>
    route.abort(),
  );
  await page.goto("/offline");
  const brand = page.locator(".entry-brand");
  // The failure has been taken in, and it is not what shows.
  await expect(brand.locator(".brand-name")).toHaveCount(1);
  await expect(brand.locator(".brand-name")).toBeHidden();
  await expect(brand.getByRole("img", { name: "WaveFlow" })).toBeVisible();
});

test("a share wears the first cover that loads", async ({ page }) => {
  await sharedTracks(page);
  await page.goto("/share/wfs_entry");
  await expect(page.locator("img.entry-sleeve")).toHaveAttribute(
    "src",
    /song-2\/cover/,
  );
  // And the row whose cover is gone keeps the plain square.
  await expect(page.locator("span.share-track-cover")).toHaveCount(1);
});
