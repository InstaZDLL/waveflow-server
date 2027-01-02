// A playlist's name, changed from its menu: on its own page and on its tile.

import { expect, type Page, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { playlists, summaryOf } from "./fixtures/catalogue";

test.beforeEach(resetAndMockApi);

/** Something to wait for, and what lets it go. */
function hold() {
  let resolve = () => {};
  const promise = new Promise<void>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

/** A server that keeps the name it is given, and what it was asked. */
async function mockNamed(page: Page) {
  const server = {
    name: "Evening",
    refuses: false as boolean | "once",
    /** The name the list alone answers: changed since the page was read. */
    listed: null as string | null,
    asks: [] as unknown[],
    /** What a write waits for before it is answered. */
    writes: Promise.resolve(),
    /** What a read waits for, once the name has changed. */
    reads: Promise.resolve(),
  };
  const now = () => ({ ...playlists[0], name: server.name });
  await page.route("**/api/v2/playlists?*", async (route) => {
    if (server.name !== "Evening") await server.reads;
    await route.fulfill({
      json: [summaryOf({ ...now(), name: server.listed ?? server.name })],
    });
  });
  await page.route("**/api/v2/playlists/playlist-1", async (route) => {
    if (route.request().method() === "PATCH") {
      const ask = route.request().postDataJSON() as { name: string };
      server.asks.push(ask);
      await server.writes;
      if (server.refuses) {
        if (server.refuses === "once") server.refuses = false;
        await route.fulfill({ status: 503, json: { error: "unavailable" } });
        return;
      }
      server.name = ask.name;
      server.listed = null;
    } else if (server.name !== "Evening") {
      await server.reads;
    }
    await route.fulfill({ json: now() });
  });
  return server;
}

const opener = (page: Page, name: string) =>
  page
    .locator("main")
    .getByRole("button", { name: `Actions for ${name}`, exact: true });

/** Opens the window from the "⋯" that names the playlist. */
async function openRename(page: Page, name: string) {
  await opener(page, name).click();
  await page.getByRole("menuitem", { name: "Rename", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: `Rename “${name}”` });
  await expect(dialog).toBeVisible();
  return dialog;
}

test("renames a playlist from its page", async ({ page }) => {
  const server = await mockNamed(page);
  await page.goto("/playlists/playlist-1");
  const dialog = await openRename(page, "Evening");
  const field = dialog.getByLabel("New name");
  // The name it has, selected: typing replaces it.
  await expect(field).toHaveValue("Evening");
  await expect(field).toBeFocused();
  await expectNoWcagViolations(page);
  await page.keyboard.type("  Night drive ");
  await page.keyboard.press("Enter");

  await expect(dialog).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "Night drive", exact: true }),
  ).toBeVisible();
  expect(server.asks).toEqual([{ name: "Night drive" }]);
  // Focus goes back to what opened the menu, under the new name.
  await expect(opener(page, "Night drive")).toBeFocused();
});

test("renames a playlist from its tile", async ({ page }) => {
  const server = await mockNamed(page);
  await page.goto("/playlists");
  const dialog = await openRename(page, "Evening");
  await dialog.getByLabel("New name").fill("Night drive");
  await dialog.getByRole("button", { name: "Rename", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator(".playlist-tile")).toContainText("Night drive");
  expect(server.asks).toEqual([{ name: "Night drive" }]);
});

test("asks nothing of an empty or an unchanged name", async ({ page }) => {
  const server = await mockNamed(page);
  await page.goto("/playlists/playlist-1");
  const dialog = await openRename(page, "Evening");
  await dialog.getByLabel("New name").fill("   ");
  await page.keyboard.press("Enter");
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("New name").fill("Evening ");
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  expect(server.asks).toEqual([]);
});

test("keeps the name typed when the server does not take it", async ({
  page,
}) => {
  const server = await mockNamed(page);
  server.refuses = true;
  await page.goto("/playlists/playlist-1");
  const dialog = await openRename(page, "Evening");
  await dialog.getByLabel("New name").fill("Night drive");
  await page.keyboard.press("Enter");
  await expect(dialog.getByRole("alert")).toHaveText(
    "The playlist could not be renamed. Try again.",
  );
  await expect(dialog.getByLabel("New name")).toHaveValue("Night drive");

  server.refuses = false;
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "Night drive", exact: true }),
  ).toBeVisible();
});

test("shows the new name before anything is read again", async ({ page }) => {
  const server = await mockNamed(page);
  const held = hold();
  server.reads = held.promise;
  await page.goto("/playlists");
  await page.locator(".playlist-tile").getByRole("link").click();
  const dialog = await openRename(page, "Evening");
  await dialog.getByLabel("New name").fill("Night drive");
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "Night drive", exact: true }),
  ).toBeVisible();
  await page.getByRole("link", { name: "All playlists" }).click();
  await expect(page.locator(".playlist-tile")).toContainText("Night drive");
  held.resolve();
});

test("says a rename failed after its window was closed", async ({ page }) => {
  const server = await mockNamed(page);
  const held = hold();
  server.writes = held.promise;
  server.refuses = true;
  await page.goto("/playlists/playlist-1");
  const dialog = await openRename(page, "Evening");
  await dialog.getByLabel("New name").fill("Night drive");
  await page.keyboard.press("Enter");
  await expect.poll(() => server.asks.length).toBe(1);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  held.resolve();
  await expect(
    page.getByText("The playlist could not be renamed. Try again."),
  ).toBeVisible();
});

test("stays open when a selection is dragged out of it", async ({ page }) => {
  await mockNamed(page);
  await page.goto("/playlists/playlist-1");
  const dialog = await openRename(page, "Evening");
  const field = await dialog.getByLabel("New name").boundingBox();
  const box = await dialog.boundingBox();
  if (!field || !box) throw new Error("the window is not drawn");
  const y = field.y + field.height / 2;
  // A click first, which puts the caret down: pressed on while the whole name
  // is selected, the text itself is dragged.
  await page.mouse.click(field.x + field.width - 20, y);
  await page.mouse.move(field.x + field.width - 20, y);
  await page.mouse.down();
  await page.mouse.move(box.x + 20, y, { steps: 3 });
  await page.mouse.move(box.x + 20, box.y - 20, { steps: 3 });
  await page.mouse.up();
  await expect(dialog).toBeVisible();

  // A click that starts on the backdrop closes it, as before.
  await page.mouse.click(box.x + 20, box.y - 20);
  await expect(dialog).toHaveCount(0);
});

test("closes when Back leads to another playlist", async ({ page }) => {
  await mockNamed(page);
  await page.route("**/api/v2/playlists/playlist-2", (route) =>
    route.fulfill({
      json: { ...playlists[0], id: "playlist-2", name: "Morning" },
    }),
  );
  await page.route("**/api/v2/playlists?*", (route) =>
    route.fulfill({
      json: [
        summaryOf(playlists[0]),
        summaryOf({ ...playlists[0], id: "playlist-2", name: "Morning" }),
      ],
    }),
  );
  await page.goto("/playlists/playlist-2");
  await expect(page.getByRole("heading", { name: "Morning" })).toBeVisible();
  // From one playlist to the other without the list between: the router's own
  // navigation, which is what leaves the page mounted.
  await page.evaluate(() => {
    window.history.pushState({}, "", "/playlists/playlist-1");
    window.dispatchEvent(new PopStateEvent("popstate"));
  });
  await expect(page.getByRole("heading", { name: "Evening" })).toBeVisible();
  const dialog = await openRename(page, "Evening");
  await page.goBack();
  await expect(page.getByRole("heading", { name: "Morning" })).toBeVisible();
  await expect(dialog).toHaveCount(0);
});

test("holds the name while it is being saved", async ({ page }) => {
  const server = await mockNamed(page);
  const held = hold();
  server.writes = held.promise;
  await page.goto("/playlists/playlist-1");
  const dialog = await openRename(page, "Evening");
  const field = dialog.getByLabel("New name");
  await field.fill("Night drive");
  await page.keyboard.press("Enter");
  await expect.poll(() => server.asks.length).toBe(1);
  await page.keyboard.type(" home");
  await expect(field).toHaveValue("Night drive");
  await expect(field).toBeFocused();
  held.resolve();
  await expect(dialog).toHaveCount(0);
});

test("sends a second name after the first, which it replaces", async ({
  page,
}) => {
  const server = await mockNamed(page);
  const held = hold();
  server.writes = held.promise;
  server.refuses = "once";
  await page.goto("/playlists/playlist-1");
  const first = await openRename(page, "Evening");
  await first.getByLabel("New name").fill("Night drive");
  await page.keyboard.press("Enter");
  await expect.poll(() => server.asks.length).toBe(1);
  await page.keyboard.press("Escape");
  await expect(first).toHaveCount(0);

  const second = await openRename(page, "Evening");
  await second.getByLabel("New name").fill("Morning");
  await page.keyboard.press("Enter");
  // Held until the first is answered.
  await page.waitForTimeout(300);
  expect(server.asks).toEqual([{ name: "Night drive" }]);
  held.resolve();
  await expect(
    page.getByRole("heading", { name: "Morning", exact: true }),
  ).toBeVisible();
  expect(server.asks).toEqual([{ name: "Night drive" }, { name: "Morning" }]);
  // The first was refused, and given up: nothing is said of it.
  await expect(
    page.getByText("The playlist could not be renamed. Try again."),
  ).toHaveCount(0);
});

test("counts a name as the server does, and says one is too long", async ({
  page,
}) => {
  const server = await mockNamed(page);
  await page.goto("/playlists/playlist-1");
  const dialog = await openRename(page, "Evening");
  const field = dialog.getByLabel("New name");
  await field.fill("n".repeat(201));
  await expect(dialog.getByRole("alert")).toHaveText(
    "A name holds up to 200 characters.",
  );
  await page.keyboard.press("Enter");
  await expect(dialog).toBeVisible();
  expect(server.asks).toEqual([]);

  // 200 characters, the last of which takes two places in a string.
  const name = `${"n".repeat(199)}🎵`;
  await field.fill(name);
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  expect(server.asks).toEqual([{ name }]);
});

test("sends a name its own page still shows, when the list shows another", async ({
  page,
}) => {
  const server = await mockNamed(page);
  // Renamed from another device: the list was read since, its page was not.
  server.listed = "Night drive";
  await page.goto("/playlists/playlist-1");
  await expect(
    page.getByRole("heading", { name: "Evening", exact: true }),
  ).toBeVisible();
  await page.getByRole("link", { name: "All playlists" }).click();
  await expect(page.locator(".playlist-tile")).toContainText("Night drive");
  const dialog = await openRename(page, "Night drive");
  await dialog.getByLabel("New name").fill("Evening");
  await page.keyboard.press("Enter");
  await expect(dialog).toHaveCount(0);
  await expect(page.locator(".playlist-tile")).toContainText("Evening");
  expect(server.asks).toEqual([{ name: "Evening" }]);
});

test("takes a name back whose rename was still being saved", async ({
  page,
}) => {
  const server = await mockNamed(page);
  const held = hold();
  server.writes = held.promise;
  await page.goto("/playlists/playlist-1");
  const first = await openRename(page, "Evening");
  await first.getByLabel("New name").fill("Night drive");
  await page.keyboard.press("Enter");
  await expect.poll(() => server.asks.length).toBe(1);
  await page.keyboard.press("Escape");

  // Opened on the old name, which is no longer the playlist's once answered.
  const second = await openRename(page, "Evening");
  held.resolve();
  await expect(
    page.locator("main h2", { hasText: "Night drive" }),
  ).toBeVisible();
  await second.getByLabel("New name").press("Enter");
  await expect(second).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "Evening", exact: true }),
  ).toBeVisible();
  expect(server.asks).toEqual([{ name: "Night drive" }, { name: "Evening" }]);
});

test("gives up on a save that is never answered, and sends the next", async ({
  page,
}) => {
  await page.clock.install();
  const server = await mockNamed(page);
  server.writes = hold().promise;
  await page.goto("/playlists/playlist-1");
  const first = await openRename(page, "Evening");
  await first.getByLabel("New name").fill("Night drive");
  await page.keyboard.press("Enter");
  await expect.poll(() => server.asks.length).toBe(1);
  await page.keyboard.press("Escape");
  const second = await openRename(page, "Evening");
  await second.getByLabel("New name").fill("Morning");
  await page.keyboard.press("Enter");
  await expect(second.getByLabel("New name")).not.toBeEditable();
  expect(server.asks).toHaveLength(1);

  // The connection is back by the time the first is given up.
  server.writes = Promise.resolve();
  await page.clock.fastForward(30_000);
  await expect(second).toHaveCount(0);
  await expect(
    page.getByRole("heading", { name: "Morning", exact: true }),
  ).toBeVisible();
  expect(server.asks).toEqual([{ name: "Night drive" }, { name: "Morning" }]);
});
