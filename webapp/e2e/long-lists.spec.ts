// Lists of thousands: what is drawn, what is kept, and what still works.

import { expect, type Page, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { albums, song } from "./fixtures/catalogue";

test.beforeEach(resetAndMockApi);

const COUNT = 1500;

/** One page of `all`, as the server cuts it. */
function paged<T>(all: T[], address: string): T[] {
  const url = new URL(address);
  const offset = Number(url.searchParams.get("offset") ?? 0);
  const limit = Number(url.searchParams.get("limit") ?? 500);
  return all.slice(offset, offset + limit);
}

async function manyAlbums(page: Page) {
  const many = Array.from({ length: COUNT }, (_, index) => ({
    ...albums[0],
    id: index === 0 ? "album-1" : `album-many-${index}`,
    title: `Record ${index + 1}`,
  }));
  await page.route("**/api/v2/albums?*", (route) =>
    route.fulfill({ json: paged(many, route.request().url()) }),
  );
}

const toEnd = (page: Page) =>
  page.evaluate(() =>
    window.scrollTo({ top: document.body.scrollHeight, behavior: "instant" }),
  );

/**
 * The album grid drew every card it held: fourteen elements a card, seventy
 * thousand for five thousand albums. It draws the rows of cards on screen,
 * and the page stays as tall as the whole catalogue.
 */
test("draws the cards of a long album grid that are on screen", async ({
  page,
}) => {
  await manyAlbums(page);
  await page.goto("/albums");
  // A card, as against the room left for those not drawn.
  const cards = page.locator(".grid > li[aria-posinset]");
  await expect(cards.first()).toContainText("Record 1");
  await expect(page.getByText(/1,?500 records/)).toBeVisible();
  expect(await cards.count()).toBeLessThan(100);
  // Each card says which it is of how many, since the list no longer does.
  await expect(cards.first()).toHaveAttribute("aria-setsize", String(COUNT));
  await expect(cards.first()).toHaveAttribute("aria-posinset", "1");
  await expectNoWcagViolations(page);

  await toEnd(page);
  await expect(cards.last()).toContainText(`Record ${COUNT}`);
  await expect(cards.last()).toHaveAttribute("aria-posinset", String(COUNT));
  await expect(page.getByText("Record 1", { exact: true })).toHaveCount(0);
  expect(await cards.count()).toBeLessThan(100);

  // The filter reads the whole catalogue, drawn or not.
  await page.getByRole("searchbox").fill("Record 777");
  // One card is a short list, drawn whole.
  await expect(page.locator(".grid > li")).toHaveCount(1);
  await expect(page.locator(".grid > li")).toContainText("Record 777");
});

/**
 * Going back to a grid puts the reader where they were. The page keeps the
 * height of the whole list from its first render, which is what the position
 * is restored against.
 */
test("returns to the place left in a long album grid", async ({ page }) => {
  await manyAlbums(page);
  await page.goto("/albums");
  const cards = page.locator(".grid > li[aria-posinset]");
  await expect(cards.first()).toContainText("Record 1");
  await page.evaluate(() =>
    window.scrollTo({ top: 20_000, behavior: "instant" }),
  );
  // A card wholly in the window, so that clicking it scrolls nothing: asked
  // until the rows of that place are the ones drawn.
  const inWindow = () =>
    cards.evaluateAll((drawn) => {
      const card = drawn.find((entry) => {
        const box = entry.getBoundingClientRect();
        return box.top > 10 && box.bottom < window.innerHeight - 110;
      });
      return card?.getAttribute("aria-posinset") ?? null;
    });
  await expect.poll(inWindow).not.toBeNull();
  const seen = await inWindow();
  // Where the page is when the click lands: pressing a card may scroll it
  // clear of the player first, so the place is read from the click itself.
  await page.evaluate(() =>
    window.addEventListener(
      "click",
      () => sessionStorage.setItem("left-at", String(window.scrollY)),
      { capture: true, once: true },
    ),
  );
  await page.locator(`.grid > li[aria-posinset="${seen}"] a`).click();
  await expect(page).toHaveURL(/\/albums\//);
  const left = Number(
    await page.evaluate(() => sessionStorage.getItem("left-at")),
  );
  expect(left).toBeGreaterThan(15_000);

  await page.goBack();
  await expect(page).toHaveURL(/\/albums$/);
  // The page scrolls smoothly, so the place is reached, not jumped to.
  await expect
    .poll(() => page.evaluate(() => Math.round(window.scrollY)))
    .toBe(Math.round(left));
  await expect(
    page.locator(`.grid > li[aria-posinset="${seen}"]`),
  ).toBeInViewport();
});

/**
 * A row that holds the focus stays drawn when it is scrolled out of sight:
 * removed, it would take the focus with it, and the next Tab would start from
 * the top of the page.
 */
test("keeps the focused row of a long list while it is scrolled away", async ({
  page,
}) => {
  const long = Array.from({ length: COUNT }, (_, index) =>
    song(index + 1, `Track ${index + 1}`, 0, false),
  );
  await page.route("**/api/v2/songs/by-genre?*", (route) =>
    route.fulfill({ json: paged(long, route.request().url()) }),
  );
  await page.goto("/genres/Art%20Pop");
  const rows = page.locator(".songs tbody tr[aria-rowindex]");
  await expect(rows.first()).toContainText("Track 1");
  expect(await rows.count()).toBeLessThan(100);

  const third = page.locator('.songs tbody tr[aria-rowindex="3"]');
  await third.locator("button.song-title").focus();
  await toEnd(page);
  await expect(rows.last()).toContainText(`Track ${COUNT}`);
  // Still there, still focused, and the rows between are not.
  await expect(third.locator("button.song-title")).toBeFocused();
  await expect(page.locator('.songs tbody tr[aria-rowindex="40"]')).toHaveCount(
    0,
  );
  // Tab goes on within the row it was in.
  await page.keyboard.press("Tab");
  const focusedRow = await page.evaluate(() =>
    document.activeElement?.closest("tr")?.getAttribute("aria-rowindex"),
  );
  expect(focusedRow).toBe("3");
  // And on to the next row, not to whatever the window is showing: the rows
  // either side of the focused one are drawn with it.
  const rowOfFocus = () =>
    page.evaluate(() =>
      document.activeElement?.closest("tr")?.getAttribute("aria-rowindex"),
    );
  for (let press = 0; press < 20 && (await rowOfFocus()) === "3"; press += 1) {
    await page.keyboard.press("Tab");
  }
  expect(await rowOfFocus()).toBe("4");
  await expectNoWcagViolations(page);
});

/**
 * A track's menu takes the focus and gives it back to the row it was opened
 * from. Opened from a row scrolled out of sight, the row has to be there
 * still when the menu closes.
 */
test("gives the focus back to a row scrolled away when its menu closes", async ({
  page,
}) => {
  const long = Array.from({ length: COUNT }, (_, index) =>
    song(index + 1, `Track ${index + 1}`, 0, false),
  );
  await page.route("**/api/v2/songs/by-genre?*", (route) =>
    route.fulfill({ json: paged(long, route.request().url()) }),
  );
  await page.goto("/genres/Art%20Pop");
  const title = page
    .locator('.songs tbody tr[aria-rowindex="3"]')
    .locator("button.song-title");
  await title.focus();
  await toEnd(page);
  await expect(
    page.locator(`.songs tbody tr[aria-rowindex="${COUNT}"]`),
  ).toBeVisible();

  await page.keyboard.press("Shift+F10");
  await expect(page.getByRole("menu")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);
  await expect(title).toBeFocused();
});

/** The artists' list is a grid of portraits, drawn the same way. */
test("draws the artists of a long list that are on screen", async ({
  page,
}) => {
  const many = Array.from({ length: COUNT }, (_, index) => ({
    id: `artist-many-${index}`,
    name: `Performer ${index + 1}`,
    album_count: 1,
    artwork_hash: null,
  }));
  await page.route("**/api/v2/artists?*", (route) =>
    route.fulfill({ json: paged(many, route.request().url()) }),
  );
  await page.goto("/artists");
  const entries = page.locator(".artist-list > li[aria-posinset]");
  await expect(entries.first()).toContainText("Performer 1");
  expect(await entries.count()).toBeLessThan(100);
  await toEnd(page);
  await expect(entries.last()).toContainText(`Performer ${COUNT}`);
  expect(await entries.count()).toBeLessThan(100);
  await expectNoWcagViolations(page);
});

/**
 * The player lies over the foot of the page. The browser scrolls what takes
 * the focus just into the window, which put row after row of a long list
 * under it: focused, and not to be seen.
 */
test("keeps what the keyboard reaches clear of the player", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await manyAlbums(page);
  await page.goto("/albums");
  const cards = page.locator(".grid li");
  await cards.first().getByRole("button", { name: /^Play/ }).click();
  const player = page.locator(".shell > .player");
  await expect(player).toBeVisible();
  await cards.first().getByRole("link").first().focus();
  const top = (await player.boundingBox())?.y ?? 0;
  for (let step = 0; step < 45; step += 1) {
    await page.keyboard.press("Tab");
    const foot = await page.evaluate(
      () => document.activeElement?.getBoundingClientRect().bottom ?? 0,
    );
    expect(foot, `after ${step + 1} tabs`).toBeLessThanOrEqual(top);
  }
});

/**
 * The other way, the top bar: what is reached going up stops under it, and
 * the bar's own search, which is always on screen, moves the page by nothing.
 */
test("keeps the page still for the top bar, and the rows clear of it", async ({
  isMobile,
  page,
}) => {
  test.skip(isMobile, "the top bar belongs to the wide layout");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await manyAlbums(page);
  await page.goto("/albums");
  const cards = page.locator(".grid li");
  await expect(cards.first()).toBeVisible();
  await page.evaluate(() => window.scrollTo({ top: 2000 }));
  await expect.poll(() => page.evaluate(() => window.scrollY)).toBe(2000);
  await page.keyboard.press("Control+k");
  const bar = page.locator(".top-bar");
  await expect(
    bar.getByRole("textbox", { name: "Search query" }),
  ).toBeFocused();
  expect(await page.evaluate(() => window.scrollY)).toBe(2000);

  const foot = await bar.evaluate(
    (node) => node.getBoundingClientRect().bottom,
  );
  // The browser centres what is off the screen; what it leaves where it is, is
  // a control on the screen and under the bar. So one is put there.
  // By its title: the list redraws its rows, and an index moves with them.
  const title = await cards
    .getByRole("button", { name: /^Play/ })
    .nth(8)
    .getAttribute("aria-label");
  const card = cards.filter({
    has: page.getByRole("button", { name: title ?? "", exact: true }),
  });
  const play = card.getByRole("button", { name: /^Play/ });
  await card
    .getByRole("button", { name: /^Add to queue/ })
    .evaluate((node) => node.focus({ preventScroll: true }));
  await play.evaluate((node) =>
    window.scrollBy({ top: node.getBoundingClientRect().top - 20 }),
  );
  await page.keyboard.press("Shift+Tab");
  await expect(play).toBeFocused();
  const top = await play.evaluate((node) => node.getBoundingClientRect().top);
  expect(top).toBeGreaterThanOrEqual(foot);
});
