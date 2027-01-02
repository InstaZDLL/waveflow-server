// Playlists: the grid of tiles and their covers, .m3u import and export,
// entries and their order, another account's lists.

import { expect, type Page, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { playlists, song, summaryOf } from "./fixtures/catalogue";
import { mock } from "./fixtures/state";

test.beforeEach(resetAndMockApi);

/** A 1×1 PNG, whole: what the mock answers for a composed cover. */
const PIXEL = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAusB9Y9Z4m8AAAAASUVORK5CYII=",
  "base64",
);

/** A playlist's tile in the grid, by the name under its cover. */
const tileOf = (page: Page, name: string) =>
  page.locator(".playlist-tile", { hasText: name });

/** Opens the "⋯" of a playlist's tile, whose entries are then on the page. */
async function openMenu(page: Page, name: string) {
  await tileOf(page, name)
    .getByRole("button", { name: `Actions for ${name}` })
    .click();
  await expect(page.getByRole("menu")).toBeVisible();
}

/**
 * A playlist file arrives, and nothing is created until the losses are shown.
 *
 * The panel is two steps because the failure it exists to prevent is a quiet
 * one: a file from another player names paths from another filesystem, so some
 * entries will not be here, and an import that silently produced a shorter
 * playlist would leave no way to know. So the first press only asks, and the
 * report is on screen — by line, with a reason — before anything is written.
 */
test("previews an .m3u import, shows what it cannot place, then imports", async ({
  page,
}) => {
  await page.goto("/playlists");
  await expect(
    page.getByRole("heading", { name: "Bring playlists from another player" }),
  ).toBeVisible();

  // The file is chosen, and only a dry run happens.
  await page.getByLabel("Choose a playlist file").setInputFiles({
    name: "Soirée.m3u",
    mimeType: "audio/x-mpegurl",
    buffer: Buffer.from("#EXTM3U\nA/01.flac\n"),
  });
  await expect(
    page.getByText("3 of 5 entries are in your library."),
  ).toBeVisible();
  expect(mock.importAsks).toEqual([{ dryRun: true, name: "Soirée" }]);
  // The name offered is the file's own, without its extension, and editable.
  await expect(page.getByLabel("Playlist name", { exact: true })).toHaveValue(
    "Soirée",
  );

  // Both losses are named, with their line and their reason.
  await expect(page.getByText("2 entries cannot be placed:")).toBeVisible();
  const losses = page.locator(".import-unresolved li");
  await expect(losses).toHaveCount(2);
  await expect(losses.first()).toContainText("Line 7");
  await expect(losses.first()).toContainText("matches several tracks");
  await expect(losses.nth(1)).toContainText("not a file in a library");
  // And the encoding, because a file that was not UTF-8 may have mangled
  // names and the reader should know which guess was made.
  await expect(
    page.getByText(
      "The file was not UTF-8 and was read as windows-1252. Check the names below before importing.",
    ),
  ).toBeVisible();

  await expectNoWcagViolations(page);

  // Cancelling writes nothing, and asks nothing more.
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByLabel("Playlist name", { exact: true })).toHaveCount(
    0,
  );
  expect(mock.importAsks).toHaveLength(1);

  // And the panel opens again after a cancel, on a fresh choice.
  //
  // **It does not pin the input being cleared between choices**, which is what
  // lets a real user re-choose a file they have just fixed: `setInputFiles`
  // fires a change event whether or not the file changed, so this harness
  // cannot tell the two apart. Removing the reset leaves these assertions
  // green — measured, not assumed.
  await page.getByLabel("Choose a playlist file").setInputFiles({
    name: "Soirée.m3u",
    mimeType: "audio/x-mpegurl",
    buffer: Buffer.from("#EXTM3U\nA/01.flac\n"),
  });
  await expect(page.getByLabel("Playlist name", { exact: true })).toBeVisible();
  expect(mock.importAsks).toHaveLength(2);

  // A name of the reader's choosing, then the commit.
  await page
    .getByLabel("Playlist name", { exact: true })
    .fill("Evening from elsewhere");
  await page.getByRole("button", { name: "Import", exact: true }).click();
  await expect(page.getByLabel("Playlist name", { exact: true })).toHaveCount(
    0,
  );
  expect(mock.importAsks[2]).toEqual({
    dryRun: false,
    name: "Evening from elsewhere",
  });
});

/**
 * Saving a playlist as a file, which is the other half of arriving with one.
 */
test("saves a playlist as an .m3u8 the next player can read", async ({
  page,
}) => {
  await page.goto("/playlists");
  await openMenu(page, "Evening");

  const download = page.waitForEvent("download");
  await page.getByRole("menuitem", { name: "Save as .m3u8" }).click();
  const saved = await download;
  // Named after the playlist, because a folder of "playlist.m3u8" is no use.
  expect(saved.suggestedFilename()).toBe("Evening.m3u8");
  expect(mock.exportAsks).toEqual(["/api/v2/playlists/playlist-1/export"]);
});

/**
 * A playlist holds a position, not a set: the same track can be on it twice.
 * Each row's rating is a radio group named after the row, and a name built
 * from the track alone put both copies in one group — the browser keeps one
 * checked radio per group, so the first copy showed no rating at all.
 */
test("shows the same track twice in a playlist, each with its rating", async ({
  page,
}) => {
  await page.route("**/api/v2/playlists/playlist-1", (route) =>
    route.fulfill({
      json: {
        ...playlists[0],
        songs: [
          song(1, "Hidden Place", 5, true),
          song(2, "Cocoon", 0, false),
          song(1, "Hidden Place", 5, true),
        ],
      },
    }),
  );
  await page.goto("/playlists/playlist-1");
  await expect(page.getByRole("heading", { name: "Evening" })).toBeVisible();

  const copies = page.getByRole("group", { name: "Rating: Hidden Place" });
  await expect(copies).toHaveCount(2);
  await expect(
    copies.first().getByRole("radio", { name: "5 stars" }),
  ).toBeChecked();
  await expect(
    copies.last().getByRole("radio", { name: "5 stars" }),
  ).toBeChecked();
});

/**
 * Another account's public playlist is listed apart from this account's own,
 * under its owner's name, and offers nothing that would change it: the server
 * answers anyone but the owner 404 (RFC-020 decision 2).
 */
test("lists another account's public playlist apart, and read-only", async ({
  page,
}) => {
  // `?*`: the page asks for the public playlists of other accounts too
  // (RFC-020), and a pattern without it matches no address with a query.
  await page.route("**/api/v2/playlists?*", (route) =>
    route.fulfill({
      json: [
        summaryOf(playlists[0]),
        summaryOf({
          ...playlists[0],
          id: "playlist-2",
          owner_id: "user-2",
          owner_username: "guest",
          name: "Guest picks",
          public: true,
        }),
      ],
    }),
  );
  await page.goto("/playlists");
  const others = page.getByRole("region", { name: "From other accounts" });
  await expect(
    others.getByRole("link", { name: /Guest picks/ }),
  ).toHaveAttribute("href", "/playlists/playlist-2");
  await expect(others.getByText("By guest")).toBeVisible();
  // Its menu holds what reads it, and nothing that would change it.
  await openMenu(page, "Guest picks");
  await expect(page.getByRole("menuitem")).toHaveText(["Save as .m3u8"]);
  await expect(page.getByRole("menuitemcheckbox")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menu")).toHaveCount(0);
  // The account's own keeps every action, the publishing switch included.
  // The queue this account left on the server is there to be appended.
  await openMenu(page, "Evening");
  await expect(page.getByRole("menuitem")).toHaveText([
    "Add queue",
    "Save as .m3u8",
    "Rename",
    "Delete",
  ]);
  await expect(
    page.getByRole("menuitemcheckbox", { name: "Visible to every account" }),
  ).toHaveAttribute("aria-checked", "false");
});

/**
 * Every action the list used to lay out as a row of buttons is in the tile's
 * menu, and does what its button did: the queue appended, the playlist
 * published, the playlist deleted.
 */
test("appends the queue, publishes and deletes from a tile's menu", async ({
  page,
}) => {
  const asks: Array<[string, unknown]> = [];
  // Published once asked to be, so the listing read after it says so.
  let published = false;
  await page.route("**/api/v2/playlists?*", (route) =>
    route.fulfill({
      json: [summaryOf({ ...playlists[0], public: published })],
    }),
  );
  await page.route("**/api/v2/playlists/playlist-1", async (route) => {
    const request = route.request();
    if (request.method() === "GET") {
      await route.fulfill({ json: playlists[0] });
      return;
    }
    const body = request.postDataJSON() as { public?: boolean } | null;
    asks.push([request.method(), body]);
    if (body?.public !== undefined) published = body.public;
    await route.fulfill(
      request.method() === "DELETE"
        ? { status: 204, body: "" }
        : { json: playlists[0] },
    );
  });
  await page.goto("/playlists");
  // The tile's own Play, so that the queue appended below is this playlist's
  // one track rather than whatever the account had queued before.
  await tileOf(page, "Evening")
    .getByRole("button", { name: "Play: Evening" })
    .click();
  await expect(page.locator(".player-track strong")).toHaveText("Hidden Place");
  await openMenu(page, "Evening");
  await page.getByRole("menuitem", { name: "Add queue" }).click();
  await expect.poll(() => asks.length).toBe(1);

  // The switch is an entry the arrow keys reach, said as on or off.
  await openMenu(page, "Evening");
  const visible = page.getByRole("menuitemcheckbox", {
    name: "Visible to every account",
  });
  await page.keyboard.press("End");
  await page.keyboard.press("ArrowUp");
  await expect(visible).toBeFocused();
  await page.keyboard.press("Enter");
  await expect.poll(() => asks.length).toBe(2);
  // Closed by a key, the menu hands focus back to the button that opened it.
  await expect(
    tileOf(page, "Evening").getByRole("button", {
      name: "Actions for Evening",
    }),
  ).toBeFocused();

  // Published, the switch says so and the tile is marked for its owner.
  await expect(
    tileOf(page, "Evening").getByText("Visible to every account"),
  ).toBeAttached();
  await openMenu(page, "Evening");
  await expect(visible).toHaveAttribute("aria-checked", "true");
  await expect(visible.locator(".track-menu-check")).toBeVisible();

  await page.getByRole("menuitem", { name: "Delete" }).click();
  await expect.poll(() => asks.length).toBe(3);
  expect(asks).toEqual([
    ["PATCH", { add: ["song-1"] }],
    ["PATCH", { public: true }],
    ["DELETE", null],
  ]);
});

/**
 * A tile's cover is the image the server composes from the playlist's first
 * albums, asked for by the version the listing gave it: once for the grid and
 * the playlist's own page together, and not at all for a playlist that has
 * nothing to compose one from.
 */
test("draws a playlist's cover on its tile and at the head of its page", async ({
  page,
}) => {
  const covered = { ...playlists[0], cover_version: "version-1" };
  const bare = {
    ...playlists[0],
    id: "playlist-2",
    name: "Bare",
    cover_version: null,
  };
  await page.route("**/api/v2/playlists?*", (route) =>
    route.fulfill({ json: [summaryOf(covered), summaryOf(bare)] }),
  );
  await page.route("**/api/v2/playlists/playlist-1", (route) =>
    route.fulfill({ json: covered }),
  );
  const asked: string[] = [];
  await page.route("**/api/v2/playlists/*/cover", async (route) => {
    asked.push(new URL(route.request().url()).pathname);
    await route.fulfill({ contentType: "image/png", body: PIXEL });
  });
  await page.goto("/playlists");
  await expect(tileOf(page, "Evening").locator("img.cover")).toBeVisible();
  // No version, no image and no question: the tile draws its own symbol.
  await expect(tileOf(page, "Bare").locator(".cover-fallback")).toBeVisible();
  await expect(tileOf(page, "Bare").locator("img")).toHaveCount(0);
  await expectNoWcagViolations(page);

  await tileOf(page, "Evening").getByRole("link").click();
  await expect(page.locator("img.album-hero-cover")).toBeVisible();
  await expect(page.locator(".album-type")).toHaveText("Playlist");
  await expect(page.getByRole("heading", { name: "Evening" })).toBeVisible();
  await expect(page.locator(".album-meta")).toContainText("1 track");
  expect(asked).toEqual(["/api/v2/playlists/playlist-1/cover"]);
});

/**
 * A playlist's owner drags a row to another place, and the move sent is the
 * one the arrows send: the position the row is shown at once moved, with the
 * track the page believes it is moving. A pointer's way — a touch screen has
 * no native drag, and keeps the arrows.
 */
test("moves a playlist entry by dragging its row", async ({
  page,
  isMobile,
}) => {
  test.skip(isMobile, "a touch screen has no native drag: the arrows move it");
  const asks: unknown[] = [];
  const listed = {
    ...playlists[0],
    songs: [
      song(1, "Hidden Place", 5, true),
      song(2, "Cocoon", 0, false),
      song(3, "Aurora", 0, false),
    ],
  };
  // The server answers the list as moved, which is what the page then shows.
  await page.route("**/api/v2/playlists/playlist-1/move", async (route) => {
    const ask = route.request().postDataJSON() as { from: number; to: number };
    asks.push(ask);
    const [moved] = listed.songs.splice(ask.from, 1);
    listed.songs.splice(ask.to, 0, moved);
    await route.fulfill({ json: listed });
  });
  await page.route("**/api/v2/playlists/playlist-1", (route) =>
    route.fulfill({ json: listed }),
  );
  await page.goto("/playlists/playlist-1");
  const row = (title: string) =>
    page.locator(".songs tbody tr", { hasText: title });
  const titles = page.locator(".songs tbody tr .song-title > span:not(.cover)");

  // The page rises into place as it opens, and a row picked up while it is
  // still moving is dropped a few pixels from where the pointer was sent.
  await expect(titles).toHaveCount(3);
  // An animation cancelled on the way rejects `finished`, and one that never
  // ends would hold this for ever: the first is as good as over, the second
  // is left running, as the accessibility pass does.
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

  // Onto the upper half of the first row: before it.
  await row("Aurora")
    .locator("td.index")
    .dragTo(row("Hidden Place"), { targetPosition: { x: 20, y: 4 } });
  await expect.poll(() => asks.length).toBe(1);
  await expect(titles).toContainText(["Aurora", "Hidden Place", "Cocoon"]);
  // Said, for a reader who cannot see the row jump.
  await expect(page.locator(".playlist-notice")).toHaveText(
    "Aurora moved to position 1",
  );

  // Downwards, onto the lower half of the last row: after it. The page is
  // scrolled to its end first, where that row is clear of the player: left to
  // scroll it into view with the pointer already down, the browser picks up
  // whichever row the scroll brought under the pointer.
  await page.evaluate(() =>
    window.scrollTo({ top: document.body.scrollHeight, behavior: "instant" }),
  );
  const last = await row("Cocoon").boundingBox();
  await row("Aurora")
    .locator("td.index")
    .dragTo(row("Cocoon"), {
      targetPosition: { x: 20, y: (last?.height ?? 40) - 4 },
    });
  await expect.poll(() => asks.length).toBe(2);
  await expect(titles).toContainText(["Hidden Place", "Cocoon", "Aurora"]);
  // The rows drag again once the list has been read: waited for, or the drop
  // below would ask nothing for want of a drag rather than of a move.
  await expect(page.locator(".playlist-notice")).toHaveText(
    "Aurora moved to position 3",
  );
  await expect(row("Aurora")).toHaveAttribute("draggable", "true");

  // Dropped on its own row, nothing is asked.
  await row("Aurora")
    .locator("td.index")
    .dragTo(row("Aurora"), { targetPosition: { x: 60, y: 4 } });
  // Long enough for a move to be sent if anything would send one.
  await page.waitForTimeout(500);
  expect(asks).toEqual([
    { from: 2, to: 0, track_id: "song-3" },
    { from: 0, to: 2, track_id: "song-3" },
  ]);
});

/** Another account's public playlist is not one a guest may reorder. */
test("offers no drag on another account's playlist", async ({
  page,
  isMobile,
}) => {
  await page.route("**/api/v2/playlists/playlist-2", (route) =>
    route.fulfill({
      json: {
        ...playlists[0],
        id: "playlist-2",
        owner_id: "user-2",
        owner_username: "guest",
        name: "Guest picks",
        public: true,
        songs: [song(1, "Hidden Place", 5, true), song(2, "Cocoon", 0, false)],
      },
    }),
  );
  await page.goto("/playlists/playlist-2");
  await expect(page.locator(".songs tbody tr")).toHaveCount(2);
  await expect(page.locator('.songs tbody tr[draggable="true"]')).toHaveCount(
    0,
  );
  // And its own rows are, for the account that owns one, where the pointer
  // is one that drags.
  await page.goto("/playlists/playlist-1");
  await expect(page.locator(".songs tbody tr")).toHaveCount(1);
  if (!isMobile) {
    await expect(page.locator('.songs tbody tr[draggable="true"]')).toHaveCount(
      1,
    );
  }
});

/**
 * A playlist's owner moves an entry and removes one, each named by the
 * position shown (RFC-020, what was still open): a move sends the track it
 * believes is there, so a list changed elsewhere is refused rather than
 * edited in the wrong place.
 */
test("moves and removes a playlist entry by the position it is shown at", async ({
  page,
}) => {
  const asks: Array<[string, unknown]> = [];
  const listed = {
    ...playlists[0],
    songs: [
      song(1, "Hidden Place", 5, true),
      song(2, "Cocoon", 0, false),
      song(3, "Aurora", 0, false),
    ],
  };
  await page.route("**/api/v2/playlists/playlist-1/move", async (route) => {
    asks.push(["move", route.request().postDataJSON()]);
    await route.fulfill({ json: listed });
  });
  await page.route("**/api/v2/playlists/playlist-1/remove", async (route) => {
    asks.push(["remove", route.request().postDataJSON()]);
    await route.fulfill({ json: listed });
  });
  // Read when the page opens, and again after each edit; anything else sent
  // here would be an edit this test did not make.
  await page.route("**/api/v2/playlists/playlist-1", async (route) => {
    if (route.request().method() !== "GET") {
      asks.push([route.request().method(), route.request().postDataJSON()]);
    }
    await route.fulfill({ json: listed });
  });
  await page.goto("/playlists/playlist-1");
  await expect(page.getByRole("heading", { name: "Evening" })).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Move Hidden Place up" }),
  ).toBeDisabled();
  await expect(
    page.getByRole("button", { name: "Move Aurora down" }),
  ).toBeDisabled();
  await page.getByRole("button", { name: "Move Cocoon down" }).click();
  await expect.poll(() => asks.length).toBe(1);
  await page
    .getByRole("button", { name: "Remove Aurora from this playlist" })
    .click();
  await expect.poll(() => asks.length).toBe(2);
  expect(asks).toEqual([
    ["move", { from: 1, to: 2, track_id: "song-2" }],
    ["remove", { position: 2, track_id: "song-3" }],
  ]);
  await expectNoWcagViolations(page);
});

/** Another account's public playlist offers none of an owner's controls. */
test("offers no move or removal on another account's playlist", async ({
  page,
}) => {
  await page.route("**/api/v2/playlists/playlist-2", (route) =>
    route.fulfill({
      json: {
        ...playlists[0],
        id: "playlist-2",
        owner_id: "user-2",
        owner_username: "guest",
        name: "Guest picks",
        public: true,
        songs: [song(1, "Hidden Place", 5, true), song(2, "Cocoon", 0, false)],
      },
    }),
  );
  await page.goto("/playlists/playlist-2");
  await expect(
    page.getByRole("heading", { name: "Guest picks" }),
  ).toBeVisible();
  await expect(page.getByText("By guest")).toBeVisible();
  await expect(page.locator(".songs tbody tr")).toHaveCount(2);
  await expect(page.getByRole("button", { name: /^Move / })).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: /from this playlist$/ }),
  ).toHaveCount(0);
});

/**
 * One entry edit at a time: the controls stay held until the edited list
 * has been read again, so a second click cannot name positions in a list the
 * first edit already changed (review of #335).
 */
test("holds a playlist's entry controls until the edited list is read again", async ({
  page,
}) => {
  const listed = {
    ...playlists[0],
    songs: [
      song(1, "Hidden Place", 5, true),
      song(2, "Cocoon", 0, false),
      song(3, "Aurora", 0, false),
    ],
  };
  await page.route("**/api/v2/playlists/playlist-1", (route) =>
    route.fulfill({ json: listed }),
  );
  let answer: () => void = () => undefined;
  const held = new Promise<void>((resolve) => {
    answer = resolve;
  });
  let moves = 0;
  await page.route("**/api/v2/playlists/playlist-1/move", async (route) => {
    moves += 1;
    await held;
    await route.fulfill({ json: listed });
  });
  await page.goto("/playlists/playlist-1");
  await page.getByRole("button", { name: "Move Cocoon down" }).click();
  await expect.poll(() => moves).toBe(1);
  for (const name of [
    "Move Cocoon up",
    "Move Hidden Place down",
    "Remove Aurora from this playlist",
  ]) {
    await expect(page.getByRole("button", { name })).toBeDisabled();
  }
  answer();
  await expect(
    page.getByRole("button", { name: "Move Cocoon up" }),
  ).toBeEnabled();
  expect(moves).toBe(1);
});

/**
 * The list of playlists is counted, not loaded: each tile says how many
 * tracks and how long, draws none of them, and opens onto the playlist's own
 * page. Every playlist drawn in full was some 100,000 elements for an account
 * with a few long ones, and the page froze for seconds each time it opened.
 */
test("lists playlists counted, and opens one onto its own page", async ({
  page,
}) => {
  const asked: string[] = [];
  page.on("request", (request) => {
    const url = new URL(request.url());
    if (url.pathname.startsWith("/api/v2/playlists")) {
      asked.push(`${url.pathname}${url.search}`);
    }
  });
  await page.goto("/playlists");
  const card = tileOf(page, "Evening");
  await expect(card).toContainText("1 track · 5:00");
  await expect(page.locator(".songs tbody tr")).toHaveCount(0);
  expect(asked).toContain("/api/v2/playlists?include_public=true&summary=true");
  expect(asked).not.toContain("/api/v2/playlists/playlist-1");

  await expectNoWcagViolations(page);

  // The tile is the way in: its cover and its name are one link.
  await expect(card.getByRole("link", { name: /Evening/ })).toHaveAttribute(
    "href",
    "/playlists/playlist-1",
  );
  await card.getByRole("link", { name: /Evening/ }).click();
  await expect(page).toHaveURL(/\/playlists\/playlist-1$/);
  await expect(page.getByRole("heading", { name: "Evening" })).toBeVisible();
  await expect(page.locator(".songs tbody tr")).toHaveCount(1);
  await expect(page.locator(".songs tbody tr").first()).toContainText(
    "Hidden Place",
  );
  await expectNoWcagViolations(page);

  await page.getByRole("link", { name: "All playlists" }).click();
  await expect(page).toHaveURL(/\/playlists$/);
});

/**
 * A long playlist draws the rows on screen and leaves room for the others:
 * the page is as tall as the whole list, and scrolling to its end shows the
 * last rows without the first ones still being there.
 */
test("draws the rows of a long playlist that are on screen", async ({
  page,
}) => {
  const long = Array.from({ length: 450 }, (_, index) =>
    song(index + 1, `Track ${index + 1}`, 0, false),
  );
  await page.route("**/api/v2/playlists/playlist-1", (route) =>
    route.fulfill({ json: { ...playlists[0], songs: long } }),
  );
  await page.goto("/playlists/playlist-1");
  // A row of the list, as against the room left for those not drawn.
  const rows = page.locator(".songs tbody tr[aria-rowindex]");
  await expect(rows.first().locator("td.index")).toHaveText("1");
  await expect(page.getByText("450 tracks")).toBeVisible();
  expect(await rows.count()).toBeLessThan(100);
  await expect(page.locator(".songs")).toHaveAttribute("aria-rowcount", "450");

  await page.evaluate(() =>
    window.scrollTo({ top: document.body.scrollHeight, behavior: "instant" }),
  );
  // Numbered by their place in the whole list, not among the rows drawn.
  await expect(rows.last().locator("td.index")).toHaveText("450");
  await expect(rows.last()).toHaveAttribute("aria-rowindex", "450");
  await expect(rows.last()).toContainText("Track 450");
  await expect(page.getByText("Track 1", { exact: true })).toHaveCount(0);
  expect(await rows.count()).toBeLessThan(100);
});

/**
 * Play on a card reads the playlist first. Two presses in a row, the first
 * answered last: the later one is what plays, and the earlier answer, arriving
 * after it, does not take the queue back.
 */
test("plays the playlist pressed last when an earlier one answers late", async ({
  page,
}) => {
  const morning = {
    ...playlists[0],
    id: "playlist-2",
    name: "Morning",
    songs: [song(2, "Cocoon", 0, false)],
  };
  await page.route("**/api/v2/playlists?*", (route) =>
    route.fulfill({ json: [summaryOf(playlists[0]), summaryOf(morning)] }),
  );
  let answer: () => void = () => undefined;
  const held = new Promise<void>((resolve) => {
    answer = resolve;
  });
  let evening = 0;
  await page.route("**/api/v2/playlists/playlist-1", async (route) => {
    evening += 1;
    await held;
    await route.fulfill({ json: playlists[0] });
  });
  await page.route("**/api/v2/playlists/playlist-2", (route) =>
    route.fulfill({ json: morning }),
  );
  await page.goto("/playlists");
  const card = (name: string) => tileOf(page, name);
  await card("Evening").getByRole("button", { name: "Play" }).click();
  await expect.poll(() => evening).toBe(1);
  await card("Morning").getByRole("button", { name: "Play" }).click();
  await expect(page.locator(".player-track strong")).toHaveText("Cocoon");

  answer();
  // Long enough for the held answer to be applied if anything would apply it.
  await page.waitForTimeout(500);
  await expect(page.locator(".player-track strong")).toHaveText("Cocoon");
});

/**
 * The same race across the page's two sections: a smart playlist pressed after
 * an ordinary one is the later press, so the ordinary one's late answer does
 * not take the queue back from it either.
 */
test("plays a smart playlist pressed after an ordinary one that answers late", async ({
  page,
}) => {
  await page.route("**/api/v2/playlists?*", (route) =>
    route.fulfill({ json: [summaryOf(playlists[0])] }),
  );
  const fresh = {
    id: "smart-1",
    owner_id: "user-1",
    owner_username: "admin",
    name: "Fresh",
    comment: null,
    public: false,
    rules: {
      match: "all",
      conditions: [],
      sort: "title",
      order: "asc",
      limit: null,
    },
    created_at: 0,
    updated_at: 0,
    evaluated_at: null,
    song_count: null,
    duration_ms: null,
  };
  await page.route("**/api/v2/smart-playlists?*", (route) =>
    route.fulfill({ json: [fresh] }),
  );
  await page.route("**/api/v2/smart-playlists/smart-1", (route) =>
    route.fulfill({
      json: {
        ...fresh,
        evaluated_at: 1,
        song_count: 1,
        duration_ms: 1000,
        songs: [song(2, "Cocoon", 0, false)],
      },
    }),
  );
  let answer: () => void = () => undefined;
  const held = new Promise<void>((resolve) => {
    answer = resolve;
  });
  let evening = 0;
  await page.route("**/api/v2/playlists/playlist-1", async (route) => {
    evening += 1;
    await held;
    await route.fulfill({ json: playlists[0] });
  });
  await page.goto("/playlists");
  await tileOf(page, "Evening").getByRole("button", { name: "Play" }).click();
  await expect.poll(() => evening).toBe(1);
  await page
    .locator(".smart-playlist", { hasText: "Fresh" })
    .getByRole("button", { name: "Play" })
    .click();
  await expect(page.locator(".player-track strong")).toHaveText("Cocoon");

  answer();
  // Long enough for the held answer to be applied if anything would apply it.
  await page.waitForTimeout(500);
  await expect(page.locator(".player-track strong")).toHaveText("Cocoon");
});
