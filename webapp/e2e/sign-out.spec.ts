// Signing out where the sidebar is not drawn (issue #594).

import { expect, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";

test.beforeEach(resetAndMockApi);

/**
 * On a phone the sidebar and its footer are not drawn, and the footer held
 * the only way out of a session. The More sheet names the account and signs
 * it out.
 */
test("signs out from the More sheet on a phone, which names the account", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "mobile", "about the phone's sheet");
  // What signing out is: the server is asked to end the session. Landing on
  // the sign-in page proves nothing by itself, since anyone may open it.
  const asked: string[] = [];
  await page.route("**/api/v2/web/auth/logout", (route) => {
    asked.push(route.request().method());
    return route.fulfill({ status: 204 });
  });
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Albums" })).toBeVisible();
  await page
    .locator(".mobile-navigation")
    .getByRole("button", { name: "More" })
    .click();
  const sheet = page.locator(".more-sheet");
  await expect(sheet.locator(".account-chip")).toContainText("listener");
  await expectNoWcagViolations(page);

  await sheet.getByRole("button", { name: "Sign out" }).click();
  await expect(page).toHaveURL(/\/login$/);
  await expect(page.getByLabel("Username")).toBeVisible();
  expect(asked).toEqual(["POST"]);
});
