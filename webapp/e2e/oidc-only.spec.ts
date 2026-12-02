// A server that signs in through its identity provider alone (RFC-031
// decision 7): the sign-in page, the setup through the provider, and an
// account made without a password.

import { expect, type Page, test } from "@playwright/test";

import { resetAndMockApi } from "./fixtures/api";

test.beforeEach(resetAndMockApi);

/** `/methods` and `/setup` as such a server answers them. */
async function providerOnly(
  page: Page,
  setupRequired: boolean,
  autostart = false,
) {
  await page.route("**/api/v2/setup", (route) =>
    route.request().method() === "GET"
      ? route.fulfill({ json: { required: setupRequired } })
      : route.fallback(),
  );
  await page.route("**/api/v2/web/auth/methods", (route) =>
    route.fulfill({
      json: {
        password: false,
        autostart,
        oidc: { name: "Mock IdP", available_here: true },
      },
    }),
  );
}

/** `start`, answering an address that comes straight back. Returns what it was sent. */
async function start(page: Page) {
  const sent: { start: unknown } = { start: null };
  await page.route("**/api/v2/web/auth/oidc/start", async (route) => {
    sent.start = route.request().postDataJSON();
    const origin = new URL(route.request().url()).origin;
    await route.fulfill({
      json: {
        redirect_to: `${origin}/login/oidc?code=the-code&state=state-only`,
        state: "state-only",
        flow: "the-sealed-attempt",
        binding: "the-binding",
        expires_at: Date.now() + 600_000,
      },
    });
  });
  return sent;
}

test("the sign-in page offers the provider alone", async ({ page }) => {
  await providerOnly(page, false);
  await page.goto("/login");
  await expect(
    page.getByRole("button", { name: "Sign in with Mock IdP" }),
  ).toBeVisible();
  await expect(page.getByLabel("Password")).toHaveCount(0);
  await expect(page.getByText("or with a password")).toHaveCount(0);
  // Exactly "Sign in": the provider's button is named "Sign in with …".
  await expect(
    page.getByRole("button", { name: "Sign in", exact: true }),
  ).toHaveCount(0);
});

test("setup goes through the provider with the setup token", async ({
  page,
}) => {
  await providerOnly(page, true);
  const sent = await start(page);
  await page.route("**/api/v2/web/auth/oidc/complete", (route) =>
    route.fulfill({
      status: 409,
      json: { code: "oidc_setup_closed", message: "closed" },
    }),
  );
  await page.goto("/login");
  await page.getByLabel("Setup token").fill("the-setup-token");
  await expect(page.getByLabel("Password")).toHaveCount(0);
  await page.getByRole("button", { name: "Set up with Mock IdP" }).click();

  await expect.poll(() => sent.start).not.toBeNull();
  expect(sent.start).toMatchObject({
    purpose: "setup",
    setup_token: "the-setup-token",
  });
  // Another setup won meanwhile: said, and nothing else.
  await expect(
    page.getByText(/^This server was set up meanwhile/),
  ).toBeVisible();
});

test("Enter in the setup token goes to the provider", async ({ page }) => {
  await providerOnly(page, true);
  const sent = await start(page);
  let passwordSetups = 0;
  await page.route("**/api/v2/setup", (route) => {
    if (route.request().method() !== "POST") return route.fallback();
    passwordSetups += 1;
    return route.fulfill({
      status: 403,
      json: { code: "password_sign_in_disabled" },
    });
  });
  await page.goto("/login");
  await page.getByLabel("Setup token").fill("the-setup-token");
  await page.getByLabel("Setup token").press("Enter");
  await expect.poll(() => sent.start).not.toBeNull();
  expect(sent.start).toMatchObject({
    purpose: "setup",
    setup_token: "the-setup-token",
  });
  expect(passwordSetups).toBe(0);
});

test("a setup closed meanwhile turns the page back to sign-in", async ({
  page,
}) => {
  let required = true;
  await page.route("**/api/v2/setup", (route) =>
    route.fulfill({ json: { required } }),
  );
  await page.route("**/api/v2/web/auth/methods", (route) =>
    route.fulfill({
      json: {
        password: false,
        oidc: { name: "Mock IdP", available_here: true },
      },
    }),
  );
  await page.route("**/api/v2/web/auth/oidc/start", (route) => {
    // Another browser finished the setup first.
    required = false;
    return route.fulfill({
      status: 409,
      json: { code: "oidc_setup_closed", message: "closed" },
    });
  });
  await page.goto("/login");
  await page.getByLabel("Setup token").fill("the-setup-token");
  await page.getByRole("button", { name: "Set up with Mock IdP" }).click();
  await expect(
    page.getByText(/^This server was set up meanwhile/),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Sign in with Mock IdP" }),
  ).toBeVisible();
  await expect(page.getByLabel("Setup token")).toHaveCount(0);
});

test("a wrong setup token is said before the browser leaves", async ({
  page,
}) => {
  await providerOnly(page, true);
  await page.route("**/api/v2/web/auth/oidc/start", (route) =>
    route.fulfill({
      status: 403,
      json: { code: "setup_token_rejected", message: "wrong" },
    }),
  );
  await page.goto("/login");
  await page.getByLabel("Setup token").fill("not-the-token");
  await page.getByRole("button", { name: "Set up with Mock IdP" }).click();
  await expect(
    page.getByText(/^This setup token is not the right one/),
  ).toBeVisible();
  expect(new URL(page.url()).pathname).toBe("/login");
});

test("an account is made without a password, its subject optional", async ({
  page,
}) => {
  await providerOnly(page, false);
  let created: unknown = null;
  await page.route("**/api/v2/admin/users", (route) => {
    if (route.request().method() !== "POST") return route.fallback();
    created = route.request().postDataJSON();
    return route.fulfill({
      status: 201,
      json: {
        id: "user-new",
        username: "newcomer",
        role: "user",
        disabled: false,
        has_subsonic_credential: false,
        folder_ids: [],
        oidc: null,
        created_by_provider: false,
        role_managed_by_provider: false,
      },
    });
  });
  await page.goto("/admin");
  await expect(page.getByText(/^Passwords are turned off/)).toBeVisible();
  await expect(
    page.getByPlaceholder("Web password, 12 characters minimum"),
  ).toHaveCount(0);
  await page.getByPlaceholder("Username").fill("newcomer");
  await page
    .getByPlaceholder("Its subject at Mock IdP (optional)")
    .fill("subject-newcomer");
  await page.getByRole("button", { name: "Create account" }).click();
  await expect.poll(() => created).not.toBeNull();
  expect(created).toEqual({
    username: "newcomer",
    oidc_subject: "subject-newcomer",
    role: "user",
  });
});

test("autostart off: shows the provider button", async ({ page }) => {
  await providerOnly(page, false, false);
  await page.goto("/login");
  await expect(
    page.getByRole("button", { name: "Sign in with Mock IdP" }),
  ).toBeVisible();
  await expect(page.getByLabel("Password")).toHaveCount(0);
  // Nothing navigated away: still on the login page.
  await expect(page).toHaveURL("/login");
});

test("autostart on: redirects to the provider at once", async ({ page }) => {
  await page.route("**/api/v2/web/auth/oidc/start", (route) => {
    const origin = new URL(route.request().url()).origin;
    return route.fulfill({
      json: {
        redirect_to: `${origin}/api/v2/auth/oidc/login?code=abc&state=xyz`,
        state: "state-only",
        flow: "flow-only",
        binding: "binding-only",
        expires_at: Date.now() + 600_000,
      },
    });
  });
  await providerOnly(page, false, true);
  await page.goto("/login");
  await expect(page).toHaveURL(
    /\/api\/v2\/auth\/oidc\/login\?code=abc&state=xyz/,
  );
});

test("signing out stays on the page; coming back signs in again", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "signs out from the sidebar");
  await providerOnly(page, false, true);
  const starts: string[] = [];
  await page.route("**/api/v2/web/auth/oidc/start", (route) => {
    starts.push(route.request().url());
    const origin = new URL(route.request().url()).origin;
    return route.fulfill({
      json: {
        redirect_to: `${origin}/api/v2/auth/oidc/login?code=abc&state=xyz`,
        state: "state-only",
        flow: "flow-only",
        binding: "binding-only",
        expires_at: Date.now() + 600_000,
      },
    });
  });

  // The fixture answers the session probe, so this lands in the app.
  await page.goto("/");
  // Dispatched rather than clicked: the sidebar's footer sits under the fixed
  // player bar at some viewports.
  await page.getByRole("button", { name: "Sign out" }).dispatchEvent("click");

  // The landing that follows the sign-out: no automatic sign-in, even though
  // the provider still holds a session.
  await expect(page).toHaveURL(/\/login$/);
  await expect(
    page.getByRole("button", { name: "Sign in with Mock IdP" }),
  ).toBeVisible();
  expect(starts).toHaveLength(0);

  // Coming back later is a new document — the dashboard's link, a reload —
  // and a fresh visit signs in again.
  await page.goto("/login");
  await expect(page).toHaveURL(
    /\/api\/v2\/auth\/oidc\/login\?code=abc&state=xyz/,
  );
  expect(starts).toHaveLength(1);
});

test("signing out goes on to the provider when the server says so", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "signs out from the sidebar");
  // Autostart on: the page the provider sends the browser back to must not
  // start another sign-in on its own.
  await providerOnly(page, false, true);
  const sent = await start(page);
  // RFC-031 decision 13: the session the provider opened ends here, and the
  // answer names the provider's own sign-out.
  await page.route("**/api/v2/web/auth/logout", (route) => {
    const origin = new URL(route.request().url()).origin;
    return route.fulfill({
      json: {
        end_session_url: `${origin}/provider/end-session?client_id=waveflow`,
      },
    });
  });
  await page.route("**/provider/end-session**", (route) =>
    route.fulfill({ contentType: "text/html", body: "<p>Signed out</p>" }),
  );

  await page.goto("/");
  await page.getByRole("button", { name: "Sign out" }).dispatchEvent("click");
  await expect(page).toHaveURL(/\/provider\/end-session\?client_id=waveflow$/);

  // The provider's redirect back: a new document, which still stays put.
  await page.goto("/login");
  await expect(
    page.getByRole("button", { name: "Sign in with Mock IdP" }),
  ).toBeVisible();
  expect(sent.start, "no automatic start on the way back").toBeNull();

  // Once only: a later visit is a fresh one, and signs in on its own.
  await page.goto("/login");
  await expect.poll(() => sent.start).not.toBeNull();
});

test("autostart on but oidc_error: shows the error, no redirect", async ({
  page,
}) => {
  await providerOnly(page, false, true);
  const sent = await start(page);
  // The code the return page puts in the address (RFC-031 decision 11).
  await page.goto("/login?oidc_error=oidc_account_unavailable");
  await expect(
    page.getByRole("button", { name: "Sign in with Mock IdP" }),
  ).toBeVisible();
  await expect(
    page.getByText(/No account on this server is linked/),
  ).toBeVisible();
  // The bare code is not shown to the reader.
  await expect(page.getByText("oidc_account_unavailable")).toHaveCount(0);
  expect(sent.start, "no automatic start").toBeNull();
});

test("a name every object inherits is not a refusal", async ({ page }) => {
  await providerOnly(page, false, true);
  const sent = await start(page);
  // `constructor` is a key of every object, not of the refusals: the page
  // says the generic failure, and still does not start on its own.
  await page.goto("/login?oidc_error=constructor");
  await expect(page.getByText(/^The sign-in did not go through/)).toBeVisible();
  expect(sent.start, "no automatic start").toBeNull();
});

test("a refusal sends the reader back without a second round trip", async ({
  page,
}) => {
  await providerOnly(page, false, true);
  let starts = 0;
  await page.route("**/api/v2/web/auth/oidc/start", async (route) => {
    starts += 1;
    const origin = new URL(route.request().url()).origin;
    await route.fulfill({
      json: {
        redirect_to: `${origin}/login/oidc?code=the-code&state=state-only`,
        state: "state-only",
        flow: "the-sealed-attempt",
        binding: "the-binding",
        expires_at: Date.now() + 600_000,
      },
    });
  });
  await page.route("**/api/v2/web/auth/oidc/complete", (route) =>
    route.fulfill({
      status: 403,
      json: { code: "oidc_not_allowed", message: "not allowed" },
    }),
  );
  // The first visit starts on its own, and the provider refuses.
  await page.goto("/login");
  await expect(
    page.getByText(/^Your identity is not in a group/),
  ).toBeVisible();
  expect(starts).toBe(1);

  // The return page's own link, which carries the refusal back.
  await page.getByRole("link", { name: "Back to sign-in" }).click();
  await expect(page).toHaveURL(/\/login\?oidc_error=oidc_not_allowed$/);
  await expect(
    page.getByText(/^Your identity is not in a group/),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Sign in with Mock IdP" }),
  ).toBeVisible();
  expect(starts, "no second automatic start").toBe(1);
});

test("autostart start failure: shows the error, stays on the page", async ({
  page,
}) => {
  await providerOnly(page, false, true);
  await page.route("**/api/v2/web/auth/oidc/start", (route) =>
    route.fulfill({
      status: 503,
      json: { code: "oidc_unavailable", message: "provider down" },
    }),
  );
  await page.goto("/login");
  await expect(
    page.getByRole("button", { name: "Sign in with Mock IdP" }),
  ).toBeVisible();
  await expect(page.getByText(/could not be reached/)).toBeVisible();
  await expect(page).toHaveURL("/login");
});
