// Signing out where the sidebar is not drawn (issue #594).

import { expect, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { signOutFromAccountMenu } from "./fixtures/navigation";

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
  const named: Array<string | null> = [];
  await page.route("**/api/v2/web/auth/logout", async (route) => {
    asked.push(route.request().method());
    named.push(await route.request().headerValue("x-waveflow-account"));
    return route.fulfill({ status: 204 });
  });
  await page.goto("/albums");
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
  // It says whose session it means: the cookie is every tab's.
  expect(named).toEqual(["user-1"]);
});

/**
 * A sign-out the server did not confirm is not one (issue #607). The cookie
 * is still good then, and a sign-in page shown all the same would hand the
 * browser to the next person with the account one page away. The client
 * stays where it is, says so beside the button, and signs out when asked
 * again and heard.
 */
test("stays signed in, and says so, when the server does not confirm the sign-out", async ({
  page,
}, testInfo) => {
  let heard = false;
  await page.route("**/api/v2/web/auth/logout", (route) =>
    heard
      ? route.fulfill({ status: 204 })
      : route.fulfill({ status: 503, json: { code: "unavailable" } }),
  );
  await page.goto("/albums");
  await expect(page.getByRole("heading", { name: "Albums" })).toBeVisible();
  const phone = testInfo.project.name === "mobile";
  if (phone) {
    await page
      .locator(".mobile-navigation")
      .getByRole("button", { name: "More" })
      .click();
  }
  // Beside the rail the way out is the account's menu in the top bar; on a
  // phone it is the sheet's button.
  const around = page.locator(phone ? ".more-sheet" : ".top-bar-account");
  const press = () =>
    phone
      ? around.getByRole("button", { name: "Sign out" }).click()
      : signOutFromAccountMenu(page);

  await press();
  await expect(around.getByRole("alert")).toContainText(
    "The sign-out could not be confirmed",
  );
  await expect(page).not.toHaveURL(/\/login$/);
  // Still the account it was, on the page it was on.
  await expect(
    around.locator(phone ? ".account-chip" : ".account-button"),
  ).toContainText("listener");

  heard = true;
  await press();
  await expect(page).toHaveURL(/\/login$/);
});
