// The home page and the Explore hub.

import { expect, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { onPhoneNavigation } from "./fixtures/navigation";

test.beforeEach(resetAndMockApi);

/**
 * `/` is the home page: something to press play on, then a glance at the
 * newest albums and the account's playlists, each shelf ending in the way to
 * the page that lists the rest. The albums it used to be are at `/albums`.
 */
test("opens on the home page, and leads from each shelf to its listing", async ({
  page,
}) => {
  await page.goto("/");
  const home = page.locator(".home");
  await expect(
    home.getByRole("heading", { name: "Recently added albums" }),
  ).toBeVisible();
  await expect(home.getByText("Post", { exact: true })).toBeVisible();
  await expect(
    home.getByRole("heading", { name: "My playlists" }),
  ).toBeVisible();
  await expect(
    home.locator(".home-cards").getByRole("link", { name: /Evening/ }),
  ).toBeVisible();
  await expectNoWcagViolations(page);

  const albums = home
    .locator(".home-shelf")
    .filter({ hasText: "Recently added albums" });
  await albums.getByRole("link", { name: "See all" }).click();
  await expect(page).toHaveURL(/\/albums$/);
  await expect(page.getByRole("heading", { name: "Albums" })).toBeVisible();
});

/**
 * The places the rail no longer lists are the hub's tiles, each at the
 * address it always had, and the hub is one step from anywhere: a row of the
 * rail, an entry of the phone's sheet.
 */
test("reaches every place the rail gave up through Explore", async ({
  page,
}) => {
  await page.goto("/albums");
  await expect(page.getByRole("heading", { name: "Albums" })).toBeVisible();
  if (await onPhoneNavigation(page)) {
    await page
      .locator(".mobile-navigation")
      .getByRole("button", { name: "More" })
      .click();
    await page
      .locator(".more-sheet")
      .getByRole("link", { name: "Explore" })
      .click();
  } else {
    await page
      .locator(".primary-navigation")
      .getByRole("link", { name: "Explore" })
      .click();
  }
  await expect(page).toHaveURL(/\/explore$/);
  const tiles = page.locator(".explore-grid").getByRole("link");
  await expect(tiles).toHaveText([
    "Genres",
    "Folders",
    "Random",
    "Recently played",
    "Statistics",
    "Now playing",
    "Radio",
    "Podcasts",
    "Offline",
  ]);
  await expectNoWcagViolations(page);

  await tiles.filter({ hasText: "Genres" }).click();
  await expect(page).toHaveURL(/\/genres$/);
  await expect(page.getByRole("heading", { name: "Genres" })).toBeVisible();
});

/** The rail is the short list: what is reached for many times a session. */
test("keeps the rail to the places reached for most", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "the rail is desktop-only");
  await page.goto("/");
  await expect(
    page.locator(".primary-navigation").getByRole("link"),
  ).toHaveText([
    "Home",
    "Explore",
    "Favourites",
    "Queue",
    "Albums",
    "Artists",
    "Songs",
    "Playlists",
  ]);
  // The other rail and the account's own places are in the foot.
  await expect(page.locator(".sidebar-footer").getByRole("link")).toHaveText([
    "Manage",
    "Settings",
  ]);
});
