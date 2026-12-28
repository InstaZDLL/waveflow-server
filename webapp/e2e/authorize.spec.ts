// The consent screen of a native sign-in, and the response it sends back.

import { expect, type Page, test } from "@playwright/test";

import { resetAndMockApi } from "./fixtures/api";
import { session } from "./fixtures/catalogue";

test.beforeEach(resetAndMockApi);

const CALLBACK = "http://127.0.0.1:49152/wf/callback";

function consentPage(redirectUri: string): string {
  const query = new URLSearchParams({
    client_id: "com.waveflow.desktop",
    redirect_uri: redirectUri,
    code_challenge: "c".repeat(43),
    code_challenge_method: "S256",
    state: "opaque-state",
    device_name: "WaveFlow Desktop",
  });
  return `/authorize?${query}`;
}

/** Stands in for the application listening on its loopback port. */
async function listen(page: Page): Promise<void> {
  await page.route(`${CALLBACK}?**`, (route) =>
    route.fulfill({ contentType: "text/html", body: "<p>Back in the app</p>" }),
  );
}

test("a refusal names the origin the page is on as its issuer", async ({
  page,
  baseURL,
}) => {
  await listen(page);
  await page.goto(consentPage(CALLBACK));
  await page.locator(".consent-actions button").last().click();
  await page.waitForURL(`${CALLBACK}?**`);
  expect([...new URL(page.url()).searchParams]).toEqual([
    ["error", "access_denied"],
    ["state", "opaque-state"],
    ["iss", baseURL],
  ]);
});

test("a redirect that already names an issuer is not offered", async ({
  page,
}) => {
  await page.goto(consentPage(`${CALLBACK}?iss=https://other.example.com`));
  await expect(page.locator("p.error")).toBeVisible();
  await expect(page.locator(".consent-actions")).toHaveCount(0);
});

/**
 * The page names the account the device would be linked to, and changing it
 * comes back to the same request (issue #592): the parameters are the native
 * client's, and it is waiting on them.
 */
test("names the account and keeps the request through a change of account", async ({
  page,
}) => {
  const request = consentPage(CALLBACK);
  // The sign-in the change of account ends in, answered as the server does.
  await page.route("**/api/v2/web/auth/login", (route) =>
    route.fulfill({ json: session }),
  );
  const asked: string[] = [];
  await page.route("**/api/v2/web/auth/logout", (route) => {
    asked.push(route.request().method());
    return route.fulfill({ status: 204 });
  });
  await page.goto(request);
  await expect(page.locator(".consent-account")).toContainText(
    "Signed in as listener.",
  );

  await page.getByRole("button", { name: "Use another account" }).click();
  await expect(page).toHaveURL(/\/login$/);
  // The session was ended on the server, not only left behind.
  expect(asked).toEqual(["POST"]);
  // What the sign-in page follows once somebody has signed in: the whole
  // address, every parameter of it.
  expect(
    await page.evaluate(() => sessionStorage.getItem("waveflow.after-login")),
  ).toBe(request);

  await page.getByLabel("Username").fill("nocturne");
  await page.getByLabel("Password").fill("correct horse battery staple");
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL((url) => url.pathname + url.search === request);
  await expect(page.locator(".consent-actions")).toBeVisible();
});
