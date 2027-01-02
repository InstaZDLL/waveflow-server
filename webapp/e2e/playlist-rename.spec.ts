// A playlist's name, changed from its menu: on its own page and on its tile.

import { expect, type Page, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { playlists, summaryOf } from "./fixtures/catalogue";

test.beforeEach(resetAndMockApi);

/** A server that keeps the name it is given, and what it was asked. */
async function mockNamed(page: Page) {
  const server = { name: "Evening", refuses: false, asks: [] as unknown[] };
  const now = () => ({ ...playlists[0], name: server.name });
  await page.route("**/api/v2/playlists?*", (route) =>
    route.fulfill({ json: [summaryOf(now())] }),
  );
  await page.route("**/api/v2/playlists/playlist-1", async (route) => {
    if (route.request().method() === "PATCH") {
      const ask = route.request().postDataJSON() as { name: string };
      server.asks.push(ask);
      if (server.refuses) {
        await route.fulfill({ status: 503, json: { error: "unavailable" } });
        return;
      }
      server.name = ask.name;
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
