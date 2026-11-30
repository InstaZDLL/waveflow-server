// Linking an account to the identity provider (RFC-031 decision 5): from
// Settings, through the provider and back, the unlink, and an invitation.

import { expect, type Page, test } from "@playwright/test";

import { resetAndMockApi } from "./fixtures/api";
import { session } from "./fixtures/catalogue";

test.beforeEach(resetAndMockApi);

/** The account's link, as `/api/v2/account/oidc` answers it. */
async function ownLink(page: Page, linked: boolean, createdByProvider = false) {
  await page.route("**/api/v2/account/oidc", (route) =>
    route.request().method() === "GET"
      ? route.fulfill({
          json: {
            provider: "Mock IdP",
            link: linked
              ? {
                  subject: "subject-1",
                  linked_at: Date.UTC(2026, 10, 1),
                  last_sign_in_at: null,
                }
              : null,
            created_by_provider: createdByProvider,
          },
        })
      : route.fallback(),
  );
}

/**
 * `start` answering an address that comes straight back to `/login/oidc`, as
 * the provider does once the person has signed in there, and `complete`
 * answering `complete`. Returns what each was sent.
 */
async function provider(
  page: Page,
  state: string,
  complete: (origin: string) => { status: number; json: unknown },
) {
  const sent: {
    start: unknown;
    startAuthorized: boolean;
    complete: unknown;
  } = { start: null, startAuthorized: false, complete: null };
  await page.route("**/api/v2/web/auth/oidc/start", async (route) => {
    sent.start = route.request().postDataJSON();
    sent.startAuthorized = Boolean(route.request().headers().authorization);
    const origin = new URL(route.request().url()).origin;
    await route.fulfill({
      json: {
        redirect_to: `${origin}/login/oidc?code=the-code&state=${state}`,
        state,
        flow: "the-sealed-attempt",
        binding: "the-binding",
        expires_at: Date.now() + 600_000,
      },
    });
  });
  await page.route("**/api/v2/web/auth/oidc/complete", async (route) => {
    sent.complete = route.request().postDataJSON();
    await route.fulfill(complete(new URL(route.request().url()).origin));
  });
  return sent;
}

test("an owner links their account from Settings and comes back to it", async ({
  page,
}) => {
  await ownLink(page, false);
  const sent = await provider(page, "state-link", (origin) => ({
    status: 200,
    json: { linked: true, return_to: `${origin}/settings` },
  }));
  await page.goto("/settings");
  await expect(page.getByText(/^Not linked\./)).toBeVisible();
  await page.getByRole("button", { name: "Link to Mock IdP" }).click();

  await expect.poll(() => sent.complete).not.toBeNull();
  expect(sent.start).toMatchObject({ purpose: "link", return_to: "/settings" });
  expect(sent.startAuthorized).toBe(true);
  expect(sent.complete).toEqual({
    flow: "the-sealed-attempt",
    binding: "the-binding",
    state: "state-link",
    code: "the-code",
    error: null,
  });
  await expect.poll(() => new URL(page.url()).pathname).toBe("/settings");
});

test("inside Home Assistant, Settings says where to link instead", async ({
  page,
}) => {
  await ownLink(page, false);
  await page.route("**/api/v2/web/auth/methods", (route) =>
    route.fulfill({
      json: {
        password: true,
        oidc: { name: "Mock IdP", available_here: false },
      },
    }),
  );
  await page.goto("/settings");
  await expect(page.getByText(/^Not linked\./)).toBeVisible();
  await expect(
    page.getByText(
      "Linking to Mock IdP is done from the server’s own address, not inside Home Assistant.",
    ),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Link to Mock IdP" }),
  ).toHaveCount(0);
});

test("a link refused says why and leads back to Settings", async ({ page }) => {
  await ownLink(page, false);
  await provider(page, "state-conflict", () => ({
    status: 409,
    json: { code: "oidc_link_conflict", message: "conflict" },
  }));
  await page.goto("/settings");
  await page.getByRole("button", { name: "Link to Mock IdP" }).click();
  await expect(
    page.getByText(
      "This identity is already linked to an account on this server, or your account already has a link.",
    ),
  ).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Back to Settings" }),
  ).toBeVisible();
});

test("unlinking asks for the password, and says when it is wrong", async ({
  page,
}) => {
  await ownLink(page, true);
  let sent: unknown = null;
  await page.route("**/api/v2/account/oidc", (route) => {
    if (route.request().method() !== "DELETE") return route.fallback();
    sent = route.request().postDataJSON();
    return route.fulfill({
      status: 403,
      json: { code: "password_incorrect", message: "wrong" },
    });
  });
  await page.goto("/settings");
  await expect(page.getByText(/^Linked /)).toBeVisible();
  await page.getByRole("button", { name: "Unlink" }).click();
  await page.getByLabel("Your password").fill("not the password");
  await page.getByRole("button", { name: "Unlink from Mock IdP" }).click();
  await expect(
    page.getByText(/^That is not this account’s password\./),
  ).toBeVisible();
  expect(sent).toEqual({ password: "not the password" });
});

test("an account the provider created is sent to an administrator to unlink", async ({
  page,
}) => {
  await ownLink(page, true, true);
  await page.goto("/settings");
  await expect(page.getByText(/^Linked /)).toBeVisible();
  await expect(
    page.getByText(/^The provider created this account/),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: "Unlink" })).toHaveCount(0);
});

test("an invitation sends whoever opens it to the provider, and signs them in", async ({
  page,
}) => {
  const sent = await provider(page, "state-invited", (origin) => ({
    status: 200,
    json: { ...session, return_to: `${origin}/` },
  }));
  await page.goto("/login/oidc/invitation#the-invitation-secret");
  await expect.poll(() => sent.complete).not.toBeNull();
  expect(sent.start).toMatchObject({
    purpose: "link",
    invitation: "the-invitation-secret",
  });
  await expect.poll(() => new URL(page.url()).pathname).toBe("/");
});

test("an invitation that no longer opens anything says so", async ({
  page,
}) => {
  await page.route("**/api/v2/web/auth/oidc/start", (route) =>
    route.fulfill({
      status: 400,
      json: { code: "oidc_failed", message: "spent" },
    }),
  );
  await page.goto("/login/oidc/invitation#a-spent-secret");
  await expect(
    page.getByText(/^This invitation no longer opens anything/),
  ).toBeVisible();
  // The secret is gone from the address bar.
  expect(new URL(page.url()).hash).toBe("");
});

test("an invitation restored from the back/forward cache stops waiting", async ({
  page,
}) => {
  let starts = 0;
  // `start` never answers: the page waits, as it does while the browser is
  // on its way to the provider.
  await page.route("**/api/v2/web/auth/oidc/start", () => {
    starts += 1;
  });
  await page.goto("/login/oidc/invitation#the-invitation-secret");
  await expect(page.getByText("Opening the invitation…")).toBeVisible();
  // What the browser fires when it brings the page back from that cache.
  await page.evaluate(() =>
    window.dispatchEvent(
      new PageTransitionEvent("pageshow", { persisted: true }),
    ),
  );
  await expect(
    page.getByText(/^Back from the provider’s page\./),
  ).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Back to sign-in" }),
  ).toBeVisible();
  expect(starts).toBe(1);
});
