// The player opened out: the sheet over the page, for a track, a station and
// an episode.

import { expect, type Page, test } from "@playwright/test";

import {
  chooseLightTheme,
  expectNoWcagViolations,
  lowestContrast,
} from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import {
  elements,
  navigateWithin,
  serveStationAndQueue,
} from "./fixtures/radio";
import {
  episode,
  resetAndMockSmartAndPodcastApi,
  state,
} from "./fixtures/smart-playlists-and-podcasts";

const sheetOf = (page: Page) =>
  page.getByRole("dialog", { name: "Now playing" });
const opener = (page: Page) =>
  page.locator(".player").getByRole("button", {
    name: "Open the listening view",
  });

/** The album playing, over its own page. */
async function playAlbum(page: Page) {
  await serveStationAndQueue(page);
  await page.goto("/albums/album-2");
  await page.getByRole("button", { name: "Play album" }).click();
  await expect(
    page.locator(".player").getByRole("button", { name: "Pause" }),
  ).toBeVisible();
}

/** The element the queue's track is heard from, itself rather than a copy. */
const heard = (page: Page) =>
  page.evaluateHandle(() => {
    const { __played } = window as unknown as {
      __played: Set<HTMLMediaElement>;
    };
    const found = [...__played].find((element) =>
      element.currentSrc.includes("/api/v2/stream/ticket-"),
    );
    if (!found) throw new Error("nothing is heard from the queue");
    return found;
  });

/** The album playing, and its sheet open over the album's page. */
async function openOverAlbum(page: Page) {
  await playAlbum(page);
  await opener(page).click();
  await expect(sheetOf(page)).toBeVisible();
  return sheetOf(page);
}

test.describe("over the queue", () => {
  test.beforeEach(resetAndMockApi);

  /**
   * Everything the bar holds, at every width: on a phone the bar drops the
   * modes, the level and the times, and the sheet is where they went. And the
   * music never notices: the element that plays is the same one throughout.
   */
  test("opens over the page with every control, and leaves the music alone", async ({
    page,
  }) => {
    await playAlbum(page);
    // Watched from before the sheet opens: the element, where it had got to,
    // and anything that interrupts it — a track started again at zero would
    // show the same source, playing.
    await expect
      .poll(async () =>
        (await heard(page)).evaluate((element) => element.currentTime),
      )
      .toBeGreaterThan(0.2);
    const element = await heard(page);
    const before = await element.evaluate((node) => {
      const interrupted: string[] = [];
      for (const type of ["pause", "seeking", "emptied", "loadstart"]) {
        node.addEventListener(type, () => interrupted.push(type));
      }
      Object.assign(node, { interrupted });
      return node.currentTime;
    });
    const sheet = sheetOf(page);
    await opener(page).click();
    await expect(sheet).toBeVisible();
    await expect(page).toHaveURL(/\/albums\/album-2$/);
    await expect(
      sheet.getByRole("heading", { name: "Hidden Place" }),
    ).toBeVisible();
    for (const name of [
      "Shuffle",
      "Previous track",
      "Pause",
      "Next track",
      "Repeat: off",
      "Mute",
    ]) {
      await expect(
        sheet.getByRole("button", { name, exact: true }),
      ).toBeVisible();
    }
    await expect(sheet.getByRole("slider", { name: "Seek" })).toBeVisible();
    await expect(sheet.getByRole("slider", { name: "Volume" })).toBeVisible();
    await expect(sheet.locator(".progress-wave")).toBeVisible();
    await expectNoWcagViolations(page);

    await page.keyboard.press("Escape");
    await expect(sheet).toHaveCount(0);
    await expect(opener(page)).toBeFocused();
    const after = await element.evaluate((node) => ({
      interrupted: (node as unknown as { interrupted: string[] }).interrupted,
      paused: node.paused,
      time: node.currentTime,
    }));
    expect(after).toMatchObject({ interrupted: [], paused: false });
    expect(after.time).toBeGreaterThan(before);
    const now = await heard(page);
    expect(await now.evaluate((node, was) => node === was, element)).toBe(true);
  });

  test("stays readable in the light", async ({ page }) => {
    await chooseLightTheme(page);
    const sheet = await openOverAlbum(page);
    await expectNoWcagViolations(page);
    // axe leaves text over a gradient to a reader; this reads the pixels.
    for (const text of [
      sheet.locator(".eyebrow"),
      sheet.locator(".player-sheet-names p"),
      sheet.locator(".player-progress > span").first(),
    ]) {
      expect(await lowestContrast(page, text)).toBeGreaterThanOrEqual(4.5);
    }
  });

  test("drives the queue the bar shows", async ({ page }) => {
    const sheet = await openOverAlbum(page);
    await sheet.getByRole("button", { name: "Next track" }).click();
    await expect(sheet.getByRole("heading", { level: 2 })).toHaveText("Cocoon");
    await expect(page.locator(".player-track strong")).toHaveText("Cocoon");
    await sheet.getByRole("button", { name: "Pause" }).click();
    await expect
      .poll(async () => (await elements(page)).queue?.paused)
      .toBe(true);
    await expect(
      sheet.getByRole("button", { name: "Play", exact: true }),
    ).toBeVisible();
  });

  /** Beside it is outside it: the page behind is one press away. */
  test("closes from its button, and from beside it", async ({ page }) => {
    const sheet = await openOverAlbum(page);
    await sheet
      .getByRole("button", { name: "Close the listening view" })
      .click();
    await expect(sheet).toHaveCount(0);
    await opener(page).click();
    await expect(sheet).toBeVisible();
    // A selection begun in the title and let go outside is not a press there.
    const title = await sheet.getByRole("heading", { level: 2 }).boundingBox();
    if (!title) throw new Error("the title has no box");
    await page.mouse.move(title.x + 4, title.y + title.height + 2);
    await page.mouse.down();
    await page.mouse.move(4, 4);
    await page.mouse.up();
    await expect(sheet).toBeVisible();
    await page.mouse.click(4, 4);
    await expect(sheet).toHaveCount(0);
  });

  /** The search's field is under the sheet, which makes way for it. */
  test("makes way for the search's keys", async ({ page }, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "the top bar's field");
    const sheet = await openOverAlbum(page);
    await page.keyboard.press("Control+k");
    await expect(sheet).toHaveCount(0);
    await expect(
      page.locator(".top-bar").getByRole("textbox", { name: "Search" }),
    ).toBeFocused();
  });

  /**
   * A way out is a way out even when it leads where the reader already is:
   * the address does not change there, and nothing else would close the sheet.
   */
  test("closes as it leads to the page, the words, the queue and the album", async ({
    page,
  }) => {
    const sheet = await openOverAlbum(page);
    for (const [link, address] of [
      ["Full page", /\/playing$/],
      ["Lyrics", /\/playing\?view=lyrics$/],
      ["Queue", /\/queue$/],
      ["Queue", /\/queue$/],
      ["Hidden Place", /\/albums\/[^/]+$/],
    ] as const) {
      if (!(await sheet.count())) await opener(page).click();
      await sheet.getByRole("link", { name: link, exact: true }).click();
      await expect(page).toHaveURL(address);
      await expect(sheet).toHaveCount(0);
    }
    expect((await elements(page)).queue?.paused).toBe(false);
  });

  /** Back is a way out too: the page changes under it, and it goes. */
  test("closes when the page under it changes", async ({ page }) => {
    await serveStationAndQueue(page);
    await page.goto("/albums/album-2");
    await page.getByRole("button", { name: "Play album" }).click();
    await navigateWithin(page, "Queue");
    await expect(page).toHaveURL(/\/queue$/);
    await opener(page).click();
    await expect(sheetOf(page)).toBeVisible();
    await page.goBack();
    await expect(page).toHaveURL(/\/albums\/album-2$/);
    await expect(sheetOf(page)).toHaveCount(0);
  });

  /**
   * One column, whole inside the sheet, whatever the window. The bar lays its
   * own parts out by naming grid cells, and those names once reached the same
   * parts in the sheet: the transport stood in a second column, cut off.
   */
  test("keeps one column inside itself, in every window", async ({
    page,
  }, testInfo) => {
    const sheet = await openOverAlbum(page);
    const windows =
      testInfo.project.name === "mobile"
        ? [
            { width: 390, height: 844 },
            { width: 320, height: 568 },
          ]
        : [
            { width: 1440, height: 900 },
            { width: 1024, height: 500 },
            { width: 821, height: 700 },
          ];
    for (const size of windows) {
      await page.setViewportSize(size);
      const layout = await sheet.evaluate(async (node) => {
        await Promise.all(
          node.getAnimations().map((animation) => animation.finished),
        );
        const outer = node.getBoundingClientRect();
        const body = node.querySelector(".player-sheet-body") as HTMLElement;
        return {
          within: outer.left >= 0 && outer.right <= window.innerWidth + 1,
          fits: outer.height <= window.innerHeight,
          spill: node.scrollWidth - node.clientWidth,
          blocks: Array.from(body.children, (child) => {
            const box = child.getBoundingClientRect();
            return {
              name: child.className || child.tagName,
              top: box.top,
              bottom: box.bottom,
              inside: box.left >= outer.left && box.right <= outer.right,
            };
          }),
        };
      });
      expect(layout.within).toBe(true);
      expect(layout.fits).toBe(true);
      expect(layout.spill).toBeLessThanOrEqual(0);
      expect(layout.blocks.length).toBeGreaterThan(5);
      layout.blocks.forEach((block, index) => {
        expect(block.inside, block.name).toBe(true);
        const before = layout.blocks[index - 1];
        if (before) {
          expect(block.top, block.name).toBeGreaterThanOrEqual(
            before.bottom - 1,
          );
        }
      });
    }
  });
});

test.describe("over a station", () => {
  test.beforeEach(resetAndMockApi);

  test("says it is live, and hands the sheet back to the queue", async ({
    page,
  }) => {
    await serveStationAndQueue(page);
    await page.goto("/albums/album-2");
    await page.getByRole("button", { name: "Play album" }).click();
    await navigateWithin(page, "Radio");
    await page.getByRole("button", { name: "Listen to Radio Nova" }).click();
    await opener(page).click();
    const sheet = sheetOf(page);
    await expect(
      sheet.getByRole("heading", { name: "Radio Nova" }),
    ).toBeVisible();
    await expect(sheet.locator(".live-badge")).toHaveText("Live");
    // Nothing to seek in, nothing to go to next, and no words to read.
    await expect(sheet.getByRole("slider", { name: "Seek" })).toHaveCount(0);
    await expect(sheet.getByRole("button", { name: "Next track" })).toHaveCount(
      0,
    );
    await expect(sheet.getByRole("link", { name: "Lyrics" })).toHaveCount(0);
    await expectNoWcagViolations(page);

    await sheet.getByRole("button", { name: "Stop and close" }).click();
    await expect(
      sheet.getByRole("heading", { name: "Hidden Place" }),
    ).toBeVisible();
    await expect
      .poll(async () => (await elements(page)).station?.paused)
      .toBe(true);
    // The button that opened it left with the station's bar.
    await page.keyboard.press("Escape");
    await expect(sheet).toHaveCount(0);
    await expect(opener(page)).toBeFocused();
  });
});

test.describe("over an episode", () => {
  test.beforeEach(resetAndMockSmartAndPodcastApi);

  test("has its line, and leads back to its show", async ({ page }) => {
    state.channels = [
      {
        id: "channel-1",
        url: null,
        title: "Night Shift",
        description: null,
        site_url: null,
        image_url: null,
        artwork_hash: null,
        status: "completed",
        error: null,
        created_at: 1,
        refreshed_at: 1,
        episode_count: 1,
        episodes: [
          episode("episode-1", "First night", {
            status: "completed",
            suffix: "wav",
            size: 8044,
            duration_ms: 30_000,
          }),
        ],
      },
    ];
    await page.goto("/podcasts?channel=channel-1");
    await page.getByRole("button", { name: "Play First night" }).click();
    await navigateWithin(page, "Playlists");
    await opener(page).click();
    const sheet = sheetOf(page);
    await expect(
      sheet.getByRole("heading", { name: "First night" }),
    ).toBeVisible();
    await expect(sheet.locator(".player-sheet-names")).toContainText(
      "Night Shift",
    );
    await expect(sheet.getByRole("slider", { name: "Seek" })).toBeVisible();
    await sheet.getByRole("link", { name: "Podcasts" }).click();
    await expect(page).toHaveURL(/\/podcasts\?channel=channel-1$/);
    await expect(sheet).toHaveCount(0);
  });
});
