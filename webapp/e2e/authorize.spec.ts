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
/** Another account than the one the suite signs in with. */
const nocturne = {
  access_token: "e2e-access-token-of-nocturne",
  user: { id: "user-2", username: "nocturne", role: "user" },
  device_id: "device-2",
};

test("names the account and keeps the request through a change of account", async ({
  page,
}) => {
  const request = consentPage(CALLBACK);
  // Whose session the browser's cookie is: the sign-in changes it, and the
  // document the browser loads next renews from it.
  let signedIn: typeof session = session;
  await page.route("**/api/v2/web/auth/refresh", (route) =>
    route.fulfill({ json: signedIn }),
  );
  await page.route("**/api/v2/web/auth/login", (route) => {
    signedIn = nocturne;
    return route.fulfill({ json: signedIn });
  });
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
  // The same request, and the other account's name on it.
  await expect(page.locator(".consent-account")).toContainText(
    "Signed in as nocturne.",
  );
});

/**
 * The account a consent links is the one the page names. A session ended
 * from another tab, and another account signed in there, leave this page
 * naming the first: its consent must not be given as the second without the
 * page saying so first.
 */
test("does not consent as an account the page has not named", async ({
  page,
}) => {
  await listen(page);
  // The cookie is another account's by the time the page consents.
  let signedIn: typeof session = session;
  await page.route("**/api/v2/web/auth/refresh", (route) =>
    route.fulfill({ json: signedIn }),
  );
  const consents: Array<string | null> = [];
  await page.route("**/api/v2/oauth/authorize", async (route) => {
    const bearer = await route.request().headerValue("authorization");
    consents.push(bearer);
    // The first session is over; the second consents.
    if (bearer !== `Bearer ${nocturne.access_token}`) {
      return route.fulfill({ status: 401, json: { error: "unauthorized" } });
    }
    return route.fulfill({
      json: { redirect_to: `${CALLBACK}?code=c&state=opaque-state` },
    });
  });
  await page.goto(consentPage(CALLBACK));
  await expect(page.locator(".consent-account")).toContainText(
    "Signed in as listener.",
  );
  signedIn = nocturne;

  await page.getByRole("button", { name: "Authorise", exact: true }).click();
  // Asked once, as the account shown, and refused; not asked again as the
  // other one. The page names who is signed in now and waits.
  await expect(page.locator(".consent-account")).toContainText(
    "Signed in as nocturne.",
  );
  await expect(page.locator("p.error")).toContainText(
    "The account signed in on this browser has changed.",
  );
  expect(consents).toEqual(["Bearer e2e-access-token"]);
  await expect(page).toHaveURL(/\/authorize\?/);

  // Named, and consented to: now it goes through.
  await page.getByRole("button", { name: "Authorise", exact: true }).click();
  await page.waitForURL(`${CALLBACK}?**`);
  expect(consents).toEqual([
    "Bearer e2e-access-token",
    `Bearer ${nocturne.access_token}`,
  ]);
});

/**
 * A sign-out the server did not hear is not one. The browser's cookie is
 * still good then, and the next page opened would sign the same account back
 * in: on the way to handing the browser to somebody else, the page says so
 * and stays.
 */
test("does not call a sign-out done when the server did not answer it", async ({
  page,
}) => {
  let refused = 0;
  await page.route("**/api/v2/web/auth/logout", (route) => {
    refused += 1;
    return route.fulfill({ status: 503, json: { error: "unavailable" } });
  });
  const request = consentPage(CALLBACK);
  await page.goto(request);
  await page.getByRole("button", { name: "Use another account" }).click();
  // The page is read again from the server, and says what happened under
  // the account the server names.
  await expect(page.locator("p.error")).toContainText(
    "The sign-out could not be confirmed",
  );
  await expect(page).toHaveURL((url) => url.pathname + url.search === request);
  await expect(page.locator(".consent-account")).toContainText(
    "Signed in as listener.",
  );
  // Nothing is left of the attempt: no address to come back to.
  expect(
    await page.evaluate(() => sessionStorage.getItem("waveflow.after-login")),
  ).toBeNull();

  // And the page is not left with its buttons closed: asked again, it asks
  // the server again.
  await page.getByRole("button", { name: "Use another account" }).click();
  await expect.poll(() => refused).toBe(2);
  await expect(page.locator("p.error")).toContainText(
    "The sign-out could not be confirmed",
  );
  await expect(
    page.getByRole("button", { name: "Authorise", exact: true }),
  ).toBeEnabled();
});

/**
 * A renewal that fails leaves the page unsure of who is signed in. It is
 * read again: with nobody signed in, the session gate sends the browser to
 * the sign-in page and keeps the request to come back to.
 */
test("keeps the request when the session is found over at the consent", async ({
  page,
}) => {
  const request = consentPage(CALLBACK);
  let alive = true;
  await page.route("**/api/v2/web/auth/refresh", (route) =>
    alive
      ? route.fulfill({ json: session })
      : route.fulfill({ status: 401, json: { error: "unauthorized" } }),
  );
  await page.route("**/api/v2/oauth/authorize", (route) =>
    route.fulfill({ status: 401, json: { error: "unauthorized" } }),
  );
  await page.goto(request);
  await expect(page.locator(".consent-actions")).toBeVisible();
  alive = false;

  await page.getByRole("button", { name: "Authorise", exact: true }).click();
  await expect(page).toHaveURL(/\/login$/);
  expect(
    await page.evaluate(() => sessionStorage.getItem("waveflow.after-login")),
  ).toBe(request);
});

/**
 * The server signs out the session of the browser's cookie. When another tab
 * has signed another account in since the page was drawn, that is not the
 * account the page shows: it is named, and nobody is signed out.
 */
test("signs nobody out when the browser is already on another account", async ({
  page,
}) => {
  let signedIn: typeof session = session;
  await page.route("**/api/v2/web/auth/refresh", (route) =>
    route.fulfill({ json: signedIn }),
  );
  const asked: string[] = [];
  await page.route("**/api/v2/web/auth/logout", (route) => {
    asked.push(route.request().method());
    return route.fulfill({ status: 204 });
  });
  await page.goto(consentPage(CALLBACK));
  await expect(page.locator(".consent-account")).toContainText(
    "Signed in as listener.",
  );
  signedIn = nocturne;

  await page.getByRole("button", { name: "Use another account" }).click();
  await expect(page.locator(".consent-account")).toContainText(
    "Signed in as nocturne.",
  );
  await expect(page.locator("p.error")).toContainText(
    "The account signed in on this browser has changed.",
  );
  expect(asked).toEqual([]);
  await expect(page).toHaveURL(/\/authorize\?/);
});
