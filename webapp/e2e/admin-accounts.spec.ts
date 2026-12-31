// An account's card in administration: deleting it, and the identity
// provider row laid out one thing per line.

import { expect, type Page, test } from "@playwright/test";

import { resetAndMockApi } from "./fixtures/api";

test.beforeEach(resetAndMockApi);

const account = (
  username: string,
  oidc: { subject: string; last_sign_in_at: number | null } | null = null,
) => ({
  id: `id-${username}`,
  username,
  role: "user",
  disabled: false,
  has_subsonic_credential: false,
  folder_ids: [],
  oidc: oidc ? { ...oidc, linked_at: Date.UTC(2026, 10, 1) } : null,
  created_by_provider: false,
  role_managed_by_provider: false,
});

/** The signed-in account (`user-1`, "listener") and `others`, in that order. */
async function accounts(page: Page, others: () => unknown[]) {
  await page.route("**/api/v2/admin/users", (route) =>
    route.request().method() === "GET"
      ? route.fulfill({
          json: [
            {
              ...account("listener"),
              id: "user-1",
              role: "admin",
              folder_ids: ["library-1"],
            },
            ...others(),
          ],
        })
      : route.fallback(),
  );
}

test("an administrator deletes another account once they have confirmed", async ({
  page,
}) => {
  let gone = false;
  let deleted: string | null = null;
  await accounts(page, () => [account("guest")]);
  // Once the account is gone, reading the list again fails: the card must go
  // all the same, from the cache, or it would offer a deletion that can only
  // answer 404.
  await page.route("**/api/v2/admin/users", (route) =>
    gone && route.request().method() === "GET"
      ? route.fulfill({
          status: 503,
          json: { code: "unavailable", message: "down" },
        })
      : route.fallback(),
  );
  await page.route("**/api/v2/admin/users/*", (route) => {
    if (route.request().method() !== "DELETE") return route.fallback();
    deleted = new URL(route.request().url()).pathname;
    gone = true;
    return route.fulfill({ status: 204 });
  });
  await page.goto("/settings/admin/accounts");

  const guest = page.locator(".user-row", { hasText: "guest" });
  const own = page.locator(".user-row", { hasText: "listener" });
  // Never offered on the account signed in here.
  await expect(own.getByRole("button", { name: "Delete account" })).toHaveCount(
    0,
  );

  await guest.getByRole("button", { name: "Delete account" }).click();
  // Nothing is sent before the confirmation, which says what goes with it.
  await expect(
    guest.getByText(/^Deleting guest removes the account/),
  ).toBeVisible();
  expect(deleted).toBeNull();
  // Waited for from before the click, so the reload that follows the
  // deletion is seen to happen, and to fail.
  const failedReload = page.waitForResponse(
    (response) =>
      new URL(response.url()).pathname === "/api/v2/admin/users" &&
      response.request().method() === "GET" &&
      response.status() === 503,
  );
  await guest.getByRole("button", { name: "Delete guest" }).click();

  await expect.poll(() => deleted).toBe("/api/v2/admin/users/guest");
  await failedReload;
  // After the failed reload: the deleted card is gone, from the cache, and
  // the rest of the list is still there.
  await expect(page.locator(".user-row", { hasText: "guest" })).toHaveCount(0);
  await expect(own).toBeVisible();
});

test("the owner of a library is told why it cannot be deleted", async ({
  page,
}) => {
  await accounts(page, () => [account("owner")]);
  await page.route("**/api/v2/admin/users/*", (route) =>
    route.request().method() === "DELETE"
      ? route.fulfill({
          status: 409,
          json: { code: "conflict", message: "conflict" },
        })
      : route.fallback(),
  );
  await page.goto("/settings/admin/accounts");

  const owner = page.locator(".user-row", { hasText: "owner" });
  await owner.getByRole("button", { name: "Delete account" }).click();
  await owner.getByRole("button", { name: "Delete owner" }).click();
  await expect(
    owner.getByText("This account owns a library, which would go with it."),
  ).toBeVisible();
  // The account is still listed: nothing was removed.
  await expect(owner).toBeVisible();
});

test("the identity provider row puts the sub and its buttons on one line, the hint below", async ({
  page,
}, testInfo) => {
  await page.route("**/api/v2/web/auth/methods", (route) =>
    route.fulfill({
      json: {
        password: true,
        oidc: { name: "Mock IdP", available_here: true },
      },
    }),
  );
  await accounts(page, () => [
    account("unlinked"),
    account("linked", {
      subject: "a".repeat(64),
      last_sign_in_at: Date.UTC(2026, 10, 30),
    }),
  ]);
  await page.goto("/settings/admin/accounts");

  const unlinked = page.locator(".user-row", { hasText: "unlinked" });
  const input = unlinked.getByPlaceholder("Subject (sub)");
  const link = unlinked.getByRole("button", { name: "Link", exact: true });
  const invite = unlinked.getByRole("button", { name: "Invitation to link" });
  const hint = unlinked.getByText(/^The sub this server receives/);
  const [inputBox, linkBox, inviteBox, hintBox] = await Promise.all(
    [input, link, invite, hint].map(async (item) => {
      await expect(item).toBeVisible();
      const box = await item.boundingBox();
      if (!box) throw new Error("not laid out");
      return box;
    }),
  );
  const middle = (box: { y: number; height: number }) => box.y + box.height / 2;
  // Wherever it wraps, the hint starts below the field and both buttons.
  expect(hintBox.y).toBeGreaterThanOrEqual(
    Math.max(
      inputBox.y + inputBox.height,
      linkBox.y + linkBox.height,
      inviteBox.y + inviteBox.height,
    ) - 1,
  );
  // With the room a desktop gives, the field and both buttons share a line;
  // a phone wraps the buttons under the field, which is what it should do.
  if (testInfo.project.name === "desktop") {
    expect(Math.abs(middle(linkBox) - middle(inputBox))).toBeLessThan(8);
    expect(Math.abs(middle(inviteBox) - middle(inputBox))).toBeLessThan(8);
  }

  // Linked: the state on its own line, the Unlink button below it, and the
  // long `sub` kept inside the card.
  const linked = page.locator(".user-row", { hasText: /^linked/ });
  const state = linked.locator(".identity-link-state");
  const unlink = linked.getByRole("button", { name: "Unlink" });
  const [stateBox, unlinkBox, cardBox] = await Promise.all(
    [state, unlink, linked].map(async (item) => {
      const box = await item.boundingBox();
      if (!box) throw new Error("not laid out");
      return box;
    }),
  );
  expect(unlinkBox.y).toBeGreaterThanOrEqual(stateBox.y + stateBox.height - 1);
  expect(stateBox.x + stateBox.width).toBeLessThanOrEqual(
    cardBox.x + cardBox.width,
  );
});
