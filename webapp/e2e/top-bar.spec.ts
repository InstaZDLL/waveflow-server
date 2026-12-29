// The bar above the page: history, the one search, the theme, the account.

import { expect, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { playlists, summaryOf } from "./fixtures/catalogue";

test.beforeEach(resetAndMockApi);

/**
 * The search is the search page's, asked from wherever the visitor is: the
 * field in the top bar opens `/search?q=…` once the typing pauses, keeps the
 * address in step as the needle changes without stacking an entry per pause,
 * and Back returns to the page that was left.
 */
test("searches from any page, and keeps the question in the address", async ({
  page,
}, testInfo) => {
  test.skip(
    testInfo.project.name !== "desktop",
    "the top bar is beside the rail",
  );
  await page.goto("/artists");
  await expect(page.getByRole("heading", { name: "Artists" })).toBeVisible();

  const field = page
    .locator(".top-bar")
    .getByRole("textbox", { name: "Search query" });
  await field.fill("post");
  await expect(page).toHaveURL(/\/search\?q=post$/);
  await expect(page.getByRole("heading", { name: "Search" })).toBeVisible();
  // One field, not two: the page's own form is the phone's.
  await expect(page.getByRole("textbox", { name: "Search query" })).toHaveCount(
    1,
  );

  await field.fill("posts");
  await expect(page).toHaveURL(/\/search\?q=posts$/);

  // One entry for the whole search: Back is the page that was left, with an
  // empty field, and Forward is the search as it ended.
  await page
    .locator(".top-bar")
    .getByRole("button", { name: "Go back" })
    .click();
  await expect(page).toHaveURL(/\/artists$/);
  await expect(field).toHaveValue("");
  await page
    .locator(".top-bar")
    .getByRole("button", { name: "Go forward" })
    .click();
  await expect(page).toHaveURL(/\/search\?q=posts$/);
  await expect(field).toHaveValue("posts");

  // An address somebody was sent is a search already asked.
  await page.goto("/search?q=vespertine");
  await expect(field).toHaveValue("vespertine");

  // Emptied, the page stays and asks nothing.
  await field.fill("");
  await expect(page).toHaveURL(/\/search$/);
});

test("brings the keyboard to the search with Ctrl K", async ({
  page,
}, testInfo) => {
  test.skip(
    testInfo.project.name !== "desktop",
    "the top bar is beside the rail",
  );
  await page.goto("/albums");
  await expect(page.getByRole("heading", { name: "Albums" })).toBeVisible();
  await page.keyboard.press("Control+k");
  await expect(
    page.locator(".top-bar").getByRole("textbox", { name: "Search query" }),
  ).toBeFocused();
});

/**
 * One press flips light and dark inside the chosen theme's family, and the
 * choice is the one the Settings page reads.
 */
test("flips the theme between light and dark from the top bar", async ({
  page,
}, testInfo) => {
  test.skip(
    testInfo.project.name !== "desktop",
    "the top bar is beside the rail",
  );
  await page.addInitScript(() => {
    if (!sessionStorage.getItem("seeded")) {
      localStorage.setItem("waveflow.theme", "midnight");
      sessionStorage.setItem("seeded", "1");
    }
  });
  await page.goto("/albums");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "midnight");

  await page.getByRole("button", { name: "Switch to the light theme" }).click();
  await expect(page.locator("html")).toHaveAttribute(
    "data-theme",
    "midnight-light",
  );
  await expect
    .poll(() => page.evaluate(() => localStorage.getItem("waveflow.theme")))
    .toBe("midnight-light");
  await expectNoWcagViolations(page);

  await page.getByRole("button", { name: "Switch to the dark theme" }).click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "midnight");
});

test("opens the account's settings from its menu", async ({
  page,
}, testInfo) => {
  test.skip(
    testInfo.project.name !== "desktop",
    "the top bar is beside the rail",
  );
  await page.goto("/albums");
  const account = page.getByRole("button", { name: "Account: listener" });
  await account.click();
  const menu = page.getByRole("menu", { name: "Account" });
  await expect(menu.getByRole("menuitem")).toHaveText(["Settings", "Sign out"]);
  await expectNoWcagViolations(page);
  await menu.getByRole("menuitem", { name: "Settings" }).click();
  await expect(page).toHaveURL(/\/settings$/);
  await expect(menu).toHaveCount(0);
});

/**
 * The rail names the account's own playlists, the ones changed last first,
 * and stops at eight: past that it points at the page that lists them all.
 * Another account's public playlist is not among them. The section folds,
 * and stays folded across a reload.
 */
test("lists a handful of the account's playlists in the rail", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "the rail is desktop-only");
  const [evening] = playlists;
  const many = Array.from({ length: 11 }, (_, index) => ({
    ...summaryOf(evening),
    id: `playlist-${index + 1}`,
    // One name longer than the rail is wide: it is cut, not scrolled to.
    name:
      index === 10
        ? "List 11, the one whose name goes on well past the rail's edge"
        : `List ${index + 1}`,
    updated_at: 1_700_000_000_000 + index,
  }));
  const foreign = {
    ...summaryOf(evening),
    id: "playlist-99",
    owner_id: "user-2",
    owner_username: "someone",
    name: "Somebody else's",
    public: true,
    updated_at: 1_800_000_000_000,
  };
  await page.route("**/api/v2/playlists?*", (route) =>
    route.fulfill({ json: [...many, foreign] }),
  );
  await page.goto("/albums");

  const section = page.locator(".rail-playlists");
  const toggle = section.getByRole("button", { name: "My playlists" });
  await expect(toggle).toHaveAttribute("aria-expanded", "true");
  await expect(section.getByRole("link")).toHaveText([
    "List 11, the one whose name goes on well past the rail's edge",
    "List 10",
    "List 9",
    "List 8",
    "List 7",
    "List 6",
    "List 5",
    "List 4",
    "All playlists",
  ]);
  await expectNoWcagViolations(page);
  const sideways = await page
    .locator(".rail-scroll")
    .evaluate((node) => node.scrollWidth - node.clientWidth);
  expect(sideways).toBeLessThanOrEqual(0);

  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await expect(section.getByRole("link")).toHaveCount(0);
  await page.reload();
  await expect(
    page
      .locator(".rail-playlists")
      .getByRole("button", { name: "My playlists" }),
  ).toHaveAttribute("aria-expanded", "false");

  await page
    .locator(".rail-playlists")
    .getByRole("button", { name: "My playlists" })
    .click();
  await page
    .locator(".rail-playlists")
    .getByRole("link", { name: "List 11" })
    .click();
  await expect(page).toHaveURL(/\/playlists\/playlist-11$/);
});
