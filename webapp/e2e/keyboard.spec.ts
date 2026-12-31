// The keyboard: what Space and the arrows do, wherever the focus is.

import { expect, type Locator, type Page, test } from "@playwright/test";

import { resetAndMockApi } from "./fixtures/api";
import { song } from "./fixtures/catalogue";
import { silentWav } from "./fixtures/media";
import { mock } from "./fixtures/state";

test.beforeEach(resetAndMockApi);

/** Presses `target` as this project's visitor does: a finger, or the mouse. */
async function press(target: Locator, isMobile: boolean) {
  if (isMobile) await target.tap();
  else await target.click();
}

/** Walks a menu with the arrow until `entry` has the focus. */
async function walkTo(page: Page, entry: Locator) {
  await expect(async () => {
    await page.keyboard.press("ArrowDown");
    await expect(entry).toBeFocused({ timeout: 50 });
  }).toPass();
}

/**
 * Serves every track as a minute of silence, which the browser really plays.
 * By ranges, as the server does: without them the browser will not seek.
 */
async function serveSilence(page: Page) {
  const audio = silentWav(60);
  await page.route("**/api/v2/tracks/*/stream-ticket", (route) =>
    route.fulfill({
      json: {
        url: "/api/v2/stream/ticket-e2e",
        expires_at: Date.now() + 60_000,
      },
    }),
  );
  await page.route("**/api/v2/stream/*", (route) => {
    const range = route.request().headers().range ?? "bytes=0-";
    const from = Number(/^bytes=(\d+)-/.exec(range)?.[1] ?? 0);
    return route.fulfill({
      status: 206,
      body: audio.subarray(from),
      headers: {
        "content-type": "audio/wav",
        "accept-ranges": "bytes",
        "content-range": `bytes ${from}-${audio.length - 1}/${audio.length}`,
      },
    });
  });
}

/**
 * Space presses the button a key brought the focus to, and plays or pauses
 * elsewhere.
 *
 * The shortcut is heard on the window, and it used to take the key from every
 * button on the page: focus on Next, Space, and the music paused instead of
 * moving on. The arrows are no button's key, so they seek from one as they do
 * from anywhere.
 */
test("leaves Space to the focused button, and keeps the shortcuts elsewhere", async ({
  page,
}) => {
  await serveSilence(page);
  await page.goto("/albums/album-2");
  await page.getByRole("button", { name: "Play album" }).click();
  const bar = page.locator("footer.player");
  const title = bar.locator(".player-track strong");
  const pause = bar.getByRole("button", { name: "Pause", exact: true });
  const play = bar.getByRole("button", { name: "Play", exact: true });
  await expect(title).toHaveText("Hidden Place");
  await expect(pause).toBeVisible();

  // By Tab from the button before it: focused from here after the click above,
  // it would count as the click's.
  const next = bar.getByRole("button", { name: "Next" });
  await pause.focus();
  await page.keyboard.press("Tab");
  await expect(next).toBeFocused();
  await page.keyboard.press("Space");
  await expect(title).toHaveText("Cocoon");
  await expect(pause).toBeVisible();

  // Once the length is known there is somewhere to seek to.
  const position = bar.locator(".player-progress input");
  await expect(position).toHaveAttribute("max", "60");
  const at = async () => Number(await position.inputValue());
  await expect(next).toBeFocused();
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await page.keyboard.press("ArrowRight");
  await expect.poll(at).toBeGreaterThanOrEqual(15);
  const forward = await at();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await expect.poll(at).toBeLessThan(forward - 5);

  // With nothing focused, and on a link, which Space does not follow.
  await next.blur();
  await page.keyboard.press("Space");
  await expect(play).toBeVisible();
  await bar.getByRole("link", { name: /^Open the album/ }).focus();
  await page.keyboard.press("Space");
  await expect(pause).toBeVisible();
  await expect(title).toHaveText("Cocoon");
});

/**
 * The same key in a menu, in the dialog the menu opens, and on a disclosure.
 *
 * Nothing is playing at the start, so a key the shortcut took would show as
 * the bar offering Pause.
 */
test("answers Space in a menu, a dialog and a disclosure", async ({ page }) => {
  await serveSilence(page);
  await page.route("**/api/v2/songs?*", (route) =>
    route.fulfill({ json: [mock.correctable.song] }),
  );
  await page.goto("/songs");
  const play = page
    .locator("footer.player")
    .getByRole("button", { name: "Play", exact: true });
  await expect(play).toBeVisible();

  const row = page.locator(".songs button.song-title").first();
  await row.focus();
  await page.keyboard.press("Shift+F10");
  const properties = page.getByRole("menuitem", { name: "Properties" });
  await properties.focus();
  await page.keyboard.press("Space");
  const close = page.getByRole("button", { name: "Close properties" });
  await expect(close).toBeVisible();
  await expect(properties).toHaveCount(0);
  await close.focus();
  await page.keyboard.press("Space");
  await expect(close).toHaveCount(0);
  await expect(row).toBeFocused();
  await expect(play).toBeVisible();

  const source = { provider: "lastfm", fetched_at: 1 };
  mock.enrichmentOf = () => ({
    state: "ready",
    bio: { summary: "A singer.", full: "A singer.\nAnd a writer.", source },
    image: null,
    similar: null,
  });
  await page.goto("/artists/artist-1");
  const more = page.locator(".artist-about details");
  await more.locator("summary").focus();
  await page.keyboard.press("Space");
  await expect(more).toHaveAttribute("open", "");
  await expect(play).toBeVisible();
});

/**
 * A press leaves the focus on what it pressed, and Space is then the player's:
 * the title just clicked would start over, and Next would move on again. From
 * there a Tab is the keyboard's, and the button it reaches answers Space.
 */
test("pauses with Space after a press, until a key moves the focus", async ({
  page,
  isMobile,
}) => {
  await serveSilence(page);
  await page.goto("/albums/album-2");
  const bar = page.locator("footer.player");
  const title = bar.locator(".player-track strong");
  const pause = bar.getByRole("button", { name: "Pause", exact: true });
  const play = bar.getByRole("button", { name: "Play", exact: true });
  const next = bar.getByRole("button", { name: "Next" });

  const row = page.locator(".songs button.song-title").first();
  await press(row, isMobile);
  await expect(title).toHaveText("Hidden Place");
  await expect(pause).toBeVisible();
  await expect(row).toBeFocused();
  await page.keyboard.press("Space");
  await expect(play).toBeVisible();
  await page.keyboard.press("Space");
  await expect(pause).toBeVisible();

  // At once after the press, while the browser may still hold the button down:
  // the key coming up must not press it, and start again what it has paused.
  await press(row, isMobile);
  await page.keyboard.press("Space");
  await page.waitForTimeout(300);
  await expect(play).toBeVisible();
  await page.keyboard.press("Space");
  await expect(pause).toBeVisible();

  await press(next, isMobile);
  await expect(title).toHaveText("Cocoon");
  await expect(pause).toBeVisible();
  await expect(next).toBeFocused();
  await page.keyboard.press("Space");
  await expect(play).toBeVisible();
  await expect(title).toHaveText("Cocoon");

  // Back to the first track, then on again by Tab and Space.
  await press(row, isMobile);
  await expect(title).toHaveText("Hidden Place");
  await press(pause, isMobile);
  await expect(play).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(next).toBeFocused();
  await page.keyboard.press("Space");
  await expect(title).toHaveText("Cocoon");
});

/**
 * A menu and a dialog focus their first control by themselves. Opened by a
 * press, that control was chosen by nobody and wears no ring, so Space stays
 * the player's; opened or walked with a key, they answer it, and so does what
 * they give the focus back to.
 */
test("answers Space in a menu and a dialog by what opened them", async ({
  page,
  isMobile,
}) => {
  await serveSilence(page);
  await page.route("**/api/v2/songs?*", (route) =>
    route.fulfill({ json: [mock.correctable.song] }),
  );
  await page.goto("/songs");
  // By their labels: what is behind a dialog has no role to be found by.
  const bar = page.locator("footer.player");
  const pause = bar.locator("button[aria-label='Pause']");
  const play = bar.locator("button[aria-label='Play']");
  await expect(play).toBeVisible();

  const opener = page.getByRole("button", { name: /^Actions for / });
  const menu = page.getByRole("menu", { name: /^Actions for / });
  const properties = page.getByRole("menuitem", { name: "Properties" });
  const close = page.getByRole("button", { name: "Close properties" });

  await press(opener, isMobile);
  await expect(menu.getByRole("menuitem").first()).toBeFocused();
  await page.keyboard.press("Space");
  await expect(pause).toBeVisible();
  await expect(menu).toBeVisible();

  await press(properties, isMobile);
  await expect(close).toBeFocused();
  await page.keyboard.press("Space");
  await expect(play).toBeVisible();
  await expect(close).toBeVisible();
  await press(close, isMobile);
  await expect(close).toHaveCount(0);

  // The same menu opened by a press, and walked from there with the arrows.
  await press(opener, isMobile);
  await walkTo(page, properties);
  await page.keyboard.press("Space");
  await expect(close).toBeFocused();
  await page.keyboard.press("Space");
  await expect(close).toHaveCount(0);
  await expect(opener).toBeFocused();
  await page.keyboard.press("Space");
  await expect(menu).toBeVisible();
  await expect(play).toBeVisible();
});

/** Opens the clip of a track that has one, in its dialog. */
async function openClip(page: Page) {
  await serveSilence(page);
  await page.route("**/api/v2/songs?*", (route) =>
    route.fulfill({
      json: [
        {
          ...song(1, "Hidden Place", 0, false),
          clip: { format: "mp4", byte_size: 1_234_567 },
        },
      ],
    }),
  );
  // A new address each time, as the server seals a new ticket.
  let tickets = 0;
  await page.route("**/api/v2/tracks/*/clip-ticket", (route) => {
    tickets += 1;
    return route.fulfill({
      json: {
        url: `/api/v2/clip-stream/ticket-${tickets}`,
        expires_at: Date.now() + 3_600_000,
      },
    });
  });
  await page.route("**/api/v2/clip-stream/*", (route) =>
    route.fulfill({ contentType: "audio/wav", body: silentWav(60) }),
  );
  await page.goto("/songs");
  await page.locator(".songs button.song-title").first().focus();
  await page.keyboard.press("Shift+F10");
  await page.getByRole("menuitem", { name: "Watch the clip" }).click();
}

/**
 * A clip has controls of its own, and Space on it is its pause: as it opens,
 * and once it has been clicked, which is a press like any other but must not
 * start the music over it.
 */
test("leaves Space to a clip, clicked or not", async ({ page, isMobile }) => {
  await openClip(page);
  const video = page.locator("video.clip-video");
  const paused = () =>
    video.evaluate((node) => (node as HTMLVideoElement).paused);
  await expect.poll(paused).toBe(false);

  const play = page.locator("footer.player button[aria-label='Play']");
  await expect(video).toBeFocused();
  await page.keyboard.press("Space");
  await expect.poll(paused).toBe(true);
  await expect(play).toHaveCount(1);

  // The browser's own controls may play it on that press: whichever way it
  // stands once they have, Space turns it over.
  await press(video, isMobile);
  await page.waitForTimeout(500);
  const before = await paused();
  await page.keyboard.press("Space");
  await expect.poll(paused).toBe(!before);
  await expect(play).toHaveCount(1);
});

/**
 * A ticket renewed under an open clip puts a new element in place of the old
 * one. It takes the focus if the old one had it, or Space would go to nothing;
 * it does not take it from the button somebody has moved to.
 */
test("leaves the focus where it is when a clip's ticket is renewed", async ({
  page,
}) => {
  await openClip(page);
  const video = page.locator("video.clip-video");
  const close = page.getByRole("button", { name: "Back to the track" });
  const expire = () =>
    video.evaluate((node) => node.dispatchEvent(new Event("error")));
  const playing = () =>
    expect
      .poll(() =>
        video.evaluate((node) => {
          const media = node as HTMLVideoElement;
          return !media.paused && media.currentTime > 0;
        }),
      )
      .toBe(true);
  await expect(video).toBeFocused();
  await playing();

  await expire();
  await expect(video).toHaveAttribute("src", /ticket-2$/);
  await expect(video).toBeFocused();
  await playing();

  await page.keyboard.press("Tab");
  await close.focus();
  await expire();
  await expect(video).toHaveAttribute("src", /ticket-3$/);
  await playing();
  await expect(close).toBeFocused();
});
