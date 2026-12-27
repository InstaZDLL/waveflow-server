// The consent screen of a native sign-in, and the response it sends back.

import { expect, type Page, test } from "@playwright/test";

import { resetAndMockApi } from "./fixtures/api";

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
