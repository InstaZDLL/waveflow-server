// "Add to a playlist": from a track's menu, an album, an artist and their
// tiles, and a playlist's rows moved by their grip with a finger.

import { expect, type Page, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { playlists, song, summaryOf } from "./fixtures/catalogue";
import { navigateWithin } from "./fixtures/radio";

test.beforeEach(resetAndMockApi);

/**
 * Two playlists of this account's, and a server that keeps what it is told of
 * their tracks. Another account's public one is listed beside them.
 */
async function servePlaylists(page: Page, held: Record<string, string[]>) {
  const names: Record<string, string> = {
    "playlist-1": "Evening",
    "playlist-2": "Morning",
  };
  const asks: Array<[string, unknown]> = [];
  const listed = () => [
    ...Object.entries(names).map(([id, name]) => ({
      ...summaryOf(playlists[0]),
      id,
      name,
      song_count: held[id].length,
    })),
    {
      ...summaryOf(playlists[0]),
      id: "playlist-9",
      owner_id: "user-2",
      owner_username: "guest",
      name: "Guest picks",
      public: true,
    },
  ];
  await page.route("**/api/v2/playlists**", async (route) => {
    const request = route.request();
    const path = new URL(request.url()).pathname;
    if (request.method() === "GET" && path === "/api/v2/playlists") {
      return route.fulfill({ json: listed() });
    }
    if (request.method() !== "POST") return route.fallback();
    const body = request.postDataJSON() as {
      name?: string;
      track_ids: string[];
    };
    if (path === "/api/v2/playlists/membership") {
      const json = Object.entries(held)
        .map(([playlist_id, tracks]) => ({
          playlist_id,
          held: body.track_ids.filter((id) => tracks.includes(id)).length,
        }))
        .filter((row) => row.held > 0);
      return route.fulfill({ json });
    }
    asks.push([path.replace("/api/v2/playlists", ""), body]);
    const [, , , , id, verb] = path.split("/");
    if (verb === "add-missing") {
      const added = body.track_ids.filter((track) => !held[id].includes(track));
      held[id].push(...added);
      return route.fulfill({ json: { added } });
    }
    if (verb === "remove-tracks") {
      const removed = body.track_ids.filter((track) =>
        held[id].includes(track),
      );
      held[id] = held[id].filter((track) => !removed.includes(track));
      return route.fulfill({ json: { removed } });
    }
    names["playlist-3"] = body.name ?? "";
    held["playlist-3"] = body.track_ids;
    return route.fulfill({
      status: 201,
      json: { ...playlists[0], id: "playlist-3", name: body.name },
    });
  });
  return asks;
}

/**
 * The window stays open: one track goes in one playlist, then in another, and
 * a second press takes it out. Each playlist says whether it holds it.
 */
test("adds a track to playlists from its menu, and takes it back", async ({
  page,
}) => {
  const asks = await servePlaylists(page, {
    "playlist-1": ["song-1"],
    "playlist-2": [],
  });
  await page.goto("/playlists/playlist-1");
  const opener = page.getByRole("button", { name: "Actions for Hidden Place" });
  await opener.click();
  await page.getByRole("menuitem", { name: "Add to a playlist…" }).click();
  const window = page.getByRole("dialog", {
    name: "Add “Hidden Place” to a playlist",
  });
  const evening = window.getByRole("button", { name: /^Evening/ });
  const morning = window.getByRole("button", { name: /^Morning/ });
  await expect(evening).toHaveAttribute("aria-pressed", "true");
  await expect(morning).toHaveAttribute("aria-pressed", "false");
  // Another account's is readable, and not one to add to.
  await expect(window.getByText("Guest picks")).toHaveCount(0);
  await expectNoWcagViolations(page);

  await morning.click();
  await expect(morning).toHaveAttribute("aria-pressed", "true");
  await expect(window.getByRole("status")).toHaveText(
    "1 track added to Morning.",
  );
  await evening.click();
  await expect(evening).toHaveAttribute("aria-pressed", "false");
  await expect(window.getByRole("status")).toHaveText(
    "1 track removed from Evening.",
  );
  expect(asks).toEqual([
    ["/playlist-2/add-missing", { track_ids: ["song-1"] }],
    ["/playlist-1/remove-tracks", { track_ids: ["song-1"] }],
  ]);

  await page.keyboard.press("Escape");
  await expect(window).toBeHidden();
  // Focus goes back to what opened the menu, not to the top of the page.
  await expect(opener).toBeFocused();
});

/**
 * An artist's tracks, from the artist's page. What a playlist held before is
 * not taken out by a second press: only what this window added is.
 */
test("adds an artist's tracks, and takes back only what it added", async ({
  page,
}) => {
  await page.route("**/api/v2/artists/artist-1/songs**", (route) =>
    route.fulfill({
      json: [
        song(1, "Hidden Place", 0, false),
        song(2, "Cocoon", 0, false),
        song(3, "Aurora", 0, false),
      ],
    }),
  );
  const asks = await servePlaylists(page, {
    "playlist-1": ["song-2"],
    "playlist-2": ["song-1", "song-2", "song-3"],
  });
  await page.goto("/artists/artist-1");
  await page
    .getByRole("button", { name: "Add to playlist", exact: true })
    .click();
  const window = page.getByRole("dialog");
  const evening = window.getByRole("button", { name: /^Evening/ });
  await expect(evening).toHaveAttribute("aria-pressed", "mixed");
  await expect(evening).toContainText("1/3");
  // It holds them all, and this window put none there: nothing to do.
  await expect(window.getByRole("button", { name: /^Morning/ })).toBeDisabled();

  // From the keyboard, on one button: it keeps the focus while it writes.
  await evening.focus();
  await page.keyboard.press("Enter");
  await expect(evening).toHaveAttribute("aria-pressed", "true");
  await expect(evening).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(evening).toHaveAttribute("aria-pressed", "mixed");
  expect(asks).toEqual([
    ["/playlist-1/add-missing", { track_ids: ["song-1", "song-2", "song-3"] }],
    ["/playlist-1/remove-tracks", { track_ids: ["song-1", "song-3"] }],
  ]);

  await window.getByLabel("New playlist").fill("Iceland");
  await window
    .getByRole("button", { name: "Create with these tracks" })
    .click();
  await expect(
    window.getByRole("button", { name: /^Iceland/ }),
  ).toHaveAttribute("aria-pressed", "true");
  expect(asks.at(-1)).toEqual([
    "",
    { name: "Iceland", track_ids: ["song-1", "song-2", "song-3"] },
  ]);
});

/**
 * An artist's tracks can take several requests to read. What the listener
 * starts meanwhile is not replaced by them, and a read that fails says so.
 */
test("does not play an artist over what was started since", async ({
  page,
}) => {
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  let answered = 0;
  await page.route("**/api/v2/artists/artist-1/songs**", async (route) => {
    await held;
    await route.fulfill({ json: [song(3, "Aurora", 0, false)] });
    answered += 1;
  });
  await page.route("**/api/v2/artists/artist-1/top-songs**", (route) =>
    route.fulfill({ json: [song(2, "Cocoon", 0, false)] }),
  );
  await page.goto("/artists/artist-1");
  const actions = page.locator(".album-actions");
  const play = actions.getByRole("button", { name: "Play", exact: true });
  await play.click();
  await expect(play).toBeDisabled();
  await page
    .locator(".artist-played tbody tr")
    .first()
    .locator("button.song-title")
    .click();
  const playing = page.locator(".player .player-track strong");
  await expect(playing).toHaveText("Cocoon");
  release();
  await expect.poll(() => answered).toBe(1);
  await expect(play).toBeEnabled();
  await expect(playing).toHaveText("Cocoon");

  await page.route("**/api/v2/artists/artist-1/songs**", (route) =>
    route.fulfill({ status: 500, json: { error: "internal" } }),
  );
  await play.click();
  await expect(page.locator("#main-content").getByRole("alert")).toHaveText(
    "The tracks could not be read. Try again.",
  );
});

/** The buttons of the bar choose too: what was asked before does not return. */
test("does not play an artist over the next track pressed since", async ({
  page,
}) => {
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route("**/api/v2/artists/artist-1/songs**", async (route) => {
    await held;
    await route.fulfill({ json: [song(9, "Aurora", 0, false)] });
  });
  await page.goto("/artists/artist-1");
  const playing = page.locator(".player .player-track strong");
  await expect(playing).toHaveText("Hidden Place");
  const play = page
    .locator(".album-actions")
    .getByRole("button", { name: "Play", exact: true });
  await play.click();
  await expect(play).toBeDisabled();
  await page
    .locator(".player")
    .getByRole("button", { name: "Next track" })
    .click();
  await expect(playing).not.toHaveText("Hidden Place");
  const chosen = await playing.innerText();
  release();
  await expect(play).toBeEnabled();
  await expect(playing).toHaveText(chosen);
});

/** Nor does it fill the queue again once that was emptied. */
test("leaves a queue emptied while an artist was being read", async ({
  page,
}) => {
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  let answered = 0;
  await page.route("**/api/v2/artists/artist-1/songs**", async (route) => {
    await held;
    await route.fulfill({ json: [song(9, "Aurora", 0, false)] });
    answered += 1;
  });
  await page.goto("/artists/artist-1");
  await expect(page.locator(".player .player-track strong")).toHaveText(
    "Hidden Place",
  );
  await page
    .locator(".album-actions")
    .getByRole("button", { name: "Play", exact: true })
    .click();
  await navigateWithin(page, "Queue");
  await page.getByRole("button", { name: "Clear queue" }).click();
  await expect(page.locator(".player")).toHaveCount(0);
  release();
  await expect.poll(() => answered).toBe(1);
  // An absence: the answer is given the time to be used.
  await page.waitForTimeout(500);
  await expect(page.locator(".player")).toHaveCount(0);
});

/** No playlist can take them: reading them again would change nothing. */
test("says when there are more tracks than a playlist holds", async ({
  page,
}) => {
  const asks = await servePlaylists(page, {
    "playlist-1": [],
    "playlist-2": [],
  });
  await page.route("**/api/v2/artists/artist-1/songs**", (route) => {
    const offset = Number(
      new URL(route.request().url()).searchParams.get("offset"),
    );
    const length = Math.min(500, 10_001 - offset);
    return route.fulfill({
      json: Array.from({ length }, (_, at) => ({ id: `many-${offset + at}` })),
    });
  });
  await page.goto("/artists/artist-1");
  await page
    .getByRole("button", { name: "Add to playlist", exact: true })
    .click();
  const window = page.getByRole("dialog");
  await expect(window.getByRole("alert")).toHaveText(
    "These are more tracks than a playlist can hold: 10,000 at most.",
  );
  await expect(window.getByRole("button", { name: /^Evening/ })).toHaveCount(0);
  expect(asks).toEqual([]);
});

/** A tile's menu is still there while its tracks are read: both are done. */
test("queues an album asked for while it is being read to play", async ({
  page,
  isMobile,
}) => {
  // A touch screen's long press on a link is the browser's.
  test.skip(isMobile);
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  let reads = 0;
  await page.route("**/api/v2/albums/album-2", async (route) => {
    reads += 1;
    await held;
    await route.fulfill({
      json: {
        id: "album-2",
        title: "Vespertine",
        songs: [song(8, "Aurora", 0, false)],
      },
    });
  });
  let queued: string[] = [];
  await page.route("**/api/v2/queue", (route) => {
    if (route.request().method() === "GET") return route.fallback();
    queued = route.request().postDataJSON().track_ids;
    return route.fulfill({ status: 204 });
  });
  await page.goto("/albums");
  const tile = page.locator(".grid li").filter({ hasText: "Vespertine" });
  for (const name of ["Play", "Add to queue", "Add to queue"]) {
    await tile.getByRole("link").first().click({ button: "right" });
    await page
      .getByRole("menu", { name: "Actions for Vespertine" })
      .getByRole("menuitem", { name, exact: true })
      .click();
  }
  release();
  await expect.poll(() => queued).toEqual(["song-8", "song-8"]);
  expect(reads).toBe(1);
});

/** A right click on an album's tile, and the button on its cover. */
test("adds an album from its tile", async ({ page, isMobile }) => {
  await servePlaylists(page, { "playlist-1": [], "playlist-2": [] });
  await page.goto("/albums");
  const tile = page.locator(".grid li").first();
  const title = await tile.locator("strong").innerText();
  const window = page.getByRole("dialog", {
    name: `Add “${title}” to a playlist`,
  });
  await tile.getByRole("button", { name: `Add to playlist: ${title}` }).click();
  await expect(window).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(window).toBeHidden();

  // A touch screen's long press on a link is the browser's.
  if (isMobile) return;
  await tile.getByRole("link").click({ button: "right" });
  const menu = page.getByRole("menu", { name: `Actions for ${title}` });
  await expect(menu.getByRole("menuitem")).toHaveText([
    "Play",
    "Add to queue",
    "Add to a playlist…",
  ]);
  await menu.getByRole("menuitem", { name: "Add to a playlist…" }).click();
  await expect(window).toBeVisible();
  await expect(menu).toHaveCount(0);
});

/**
 * A finger on the grip holds the row, and the move sent is the one the arrows
 * send. Anywhere else on the row a finger scrolls, or opens the menu.
 */
test("moves a playlist entry by its grip with a finger", async ({ page }) => {
  const asks: unknown[] = [];
  const listed = {
    ...playlists[0],
    songs: [
      song(1, "Hidden Place", 5, true),
      song(2, "Cocoon", 0, false),
      song(3, "Aurora", 0, false),
    ],
  };
  await page.route("**/api/v2/playlists/playlist-1/move", async (route) => {
    asks.push(route.request().postDataJSON());
    await route.fulfill({ json: listed });
  });
  await page.route("**/api/v2/playlists/playlist-1", (route) =>
    route.fulfill({ json: listed }),
  );
  await page.goto("/playlists/playlist-1");
  const rows = page.locator(".songs tbody tr");
  await expect(rows.locator(".row-grip")).toHaveCount(3);

  /** One finger from `from`'s grip to the given height of `over`. */
  const drag = (from: number, over: number, at: number, end = "pointerup") =>
    page.evaluate(
      async ([from, over, at, end]) => {
        const shown = [...document.querySelectorAll(".songs tbody tr")];
        const grip = shown[from].querySelector(".row-grip");
        const send = (type: string, target: Element, x: number, y: number) =>
          target.dispatchEvent(
            new PointerEvent(type, {
              bubbles: true,
              pointerId: 7,
              pointerType: "touch",
              clientX: x,
              clientY: y,
            }),
          );
        const held = grip?.getBoundingClientRect();
        if (!grip || !held) throw new Error("no grip");
        const x = held.left + held.width / 2;
        send("pointerdown", grip, x, held.top + 4);
        const frame = () =>
          new Promise((resolve) => requestAnimationFrame(resolve));
        await frame();
        await frame();
        const box = shown[over].getBoundingClientRect();
        send("pointermove", grip, x, box.top + box.height * at);
        await frame();
        const marked = shown[over].className;
        send(end, grip, x, box.top + box.height * at);
        return marked;
      },
      [from, over, at, end] as const,
    );

  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter(
          (animation) =>
            animation.effect?.getComputedTiming().endTime !== Infinity,
        )
        .map((animation) => animation.finished.catch(() => undefined)),
    ),
  );
  await rows.nth(1).scrollIntoViewIfNeeded();

  expect(await drag(2, 1, 0.2)).toContain("drop-before");
  await expect.poll(() => asks.length).toBe(1);
  await expect(page.locator(".playlist-notice")).toHaveText(
    "Aurora moved to position 2",
  );
  // A gesture the browser takes over moves nothing.
  await drag(2, 1, 0.2, "pointercancel");
  await page.waitForTimeout(300);
  expect(asks).toEqual([{ from: 2, to: 1, track_id: "song-3" }]);
});
