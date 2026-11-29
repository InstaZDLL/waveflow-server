// Signing in through an identity provider (RFC-031): the button, the provider's
// return to /login/oidc, and the same-origin call that completes it.

import { expect, test } from "@playwright/test";

import { resetAndMockApi } from "./fixtures/api";
import { session } from "./fixtures/catalogue";

test.beforeEach(resetAndMockApi);

/**
 * Answers `/methods` with a provider, and `start` with an address that comes
 * straight back to `/login/oidc` — what the provider does once the person has
 * signed in there. Returns what `start` and `complete` were sent.
 */
async function mockProvider(
  page: import("@playwright/test").Page,
  complete: { status: number; json: unknown },
) {
  const sent: { start: unknown; complete: unknown } = {
    start: null,
    complete: null,
  };
  await page.route("**/api/v2/setup", (route) =>
    route.fulfill({ json: { required: false } }),
  );
  await page.route("**/api/v2/web/auth/methods", (route) =>
    route.fulfill({
      json: {
        password: true,
        oidc: { name: "Mock IdP", available_here: true },
      },
    }),
  );
  await page.route("**/api/v2/web/auth/oidc/start", async (route) => {
    sent.start = route.request().postDataJSON();
    const origin = new URL(route.request().url()).origin;
    await route.fulfill({
      json: {
        redirect_to: `${origin}/login/oidc?code=the-code&state=state-1`,
        state: "state-1",
        flow: "the-sealed-attempt",
        binding: "the-binding",
        expires_at: Date.now() + 600_000,
      },
    });
  });
  await page.route("**/api/v2/web/auth/oidc/complete", async (route) => {
    sent.complete = route.request().postDataJSON();
    // The server answers an absolute address on its own origin, whichever
    // port the preview was given.
    const origin = new URL(route.request().url()).origin;
    await route.fulfill(
      complete.status === 200
        ? {
            status: 200,
            json: { ...(complete.json as object), return_to: `${origin}/` },
          }
        : complete,
    );
  });
  return sent;
}

test("signing in through the provider completes on this origin and lands home", async ({
  page,
}) => {
  const sent = await mockProvider(page, { status: 200, json: session });
  await page.goto("/login");
  // The desktop's address, left behind by the detour through sign-in.
  await page.evaluate(() =>
    sessionStorage.setItem("waveflow.after-login", "/authorize?client_id=d"),
  );
  await page.getByRole("button", { name: "Sign in with Mock IdP" }).click();

  await expect.poll(() => sent.complete).not.toBeNull();
  expect(sent.start).toMatchObject({
    purpose: "sign_in",
    return_to: "/authorize?client_id=d",
  });
  // The attempt this tab kept, the provider's code and state: nothing else.
  expect(sent.complete).toEqual({
    flow: "the-sealed-attempt",
    binding: "the-binding",
    state: "state-1",
    code: "the-code",
    error: null,
  });
  await expect.poll(() => new URL(page.url()).pathname).toBe("/");
  // Used, so gone.
  expect(
    await page.evaluate(() => sessionStorage.getItem("waveflow.after-login")),
  ).toBeNull();
});

test("a refusal is said in words, with the way back", async ({ page }) => {
  await mockProvider(page, {
    status: 403,
    json: { code: "oidc_account_unavailable", message: "refused" },
  });
  await page.goto("/login");
  await page.evaluate(() =>
    sessionStorage.setItem("waveflow.after-login", "/authorize?client_id=d"),
  );
  await page.getByRole("button", { name: "Sign in with Mock IdP" }).click();
  await expect(
    page.getByText(
      "No account on this server is linked to your identity, and none could be created. Ask its administrator.",
    ),
  ).toBeVisible();
  // The code is gone from the address bar.
  expect(new URL(page.url()).search).toBe("");
  await expect(
    page.getByRole("link", { name: "Back to sign-in" }),
  ).toBeVisible();
  // A refusal keeps the desktop's address, for the retry.
  expect(
    await page.evaluate(() => sessionStorage.getItem("waveflow.after-login")),
  ).toBe("/authorize?client_id=d");
});

test("the button is freed when the page comes back from the back/forward cache", async ({
  page,
}) => {
  await mockProvider(page, { status: 200, json: session });
  // `start` never answers: the button stays held while it is pending.
  await page.route("**/api/v2/web/auth/oidc/start", () => undefined);
  await page.goto("/login");
  // Labelled "Please wait…" while held, so found by its class.
  const button = page.locator("button.login-provider");
  await page.getByRole("button", { name: "Sign in with Mock IdP" }).click();
  await expect(button).toBeDisabled();
  // An ordinary `pageshow` frees nothing…
  await page.evaluate(() =>
    window.dispatchEvent(
      new PageTransitionEvent("pageshow", { persisted: false }),
    ),
  );
  await expect(button).toBeDisabled();
  // …a restore from the cache, as after Back from the provider, does.
  await page.evaluate(() =>
    window.dispatchEvent(
      new PageTransitionEvent("pageshow", { persisted: true }),
    ),
  );
  await expect(button).toBeEnabled();
  await expect(button).toHaveText("Sign in with Mock IdP");
});

test("a return this tab did not start asks the server nothing", async ({
  page,
}) => {
  const sent = await mockProvider(page, { status: 200, json: session });
  await page.goto("/login/oidc?code=planted&state=not-from-this-tab");
  await expect(
    page.getByText(
      "The sign-in did not go through. Start again from the sign-in page.",
    ),
  ).toBeVisible();
  expect(sent.complete).toBeNull();
});
