// Maintenance › MusicBrainz (RFC-032): what the server found for a library's
// albums, decided by its owners and managers.

import { expect, type Page, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { library } from "./fixtures/catalogue";
import { enrichment, match } from "./fixtures/enrichment";
import { mock } from "./fixtures/state";

test.beforeEach(resetAndMockApi);

const ROOT = "/api/v2/libraries/library-1/enrichment";

/** What names the release that was shown. */
const SHOWN = '{"release_id":"1b022e01-4da6-387b-8658-8678046e4cef"}';

const row = (page: Page, title: string) =>
  page.locator(".match-row").filter({ hasText: title });

const filters = (page: Page) =>
  page.getByRole("list", { name: "Matches" }).getByRole("link");

/**
 * The page opens on what is sure, says what each release would give, and one
 * click accepts an album, which is then found among the applied ones and can
 * be taken back in two.
 */
test("accepts an album and takes it back", async ({ page }) => {
  enrichment.albums = [
    match("one", "First Record"),
    match("two", "Second Record", { state: "pending", paired_tracks: 1 }),
  ];
  await page.goto("/maintenance/musicbrainz");
  await expect(filters(page)).toHaveText([
    /Sure\s*1/,
    /To check\s*1/,
    /Applied\s*0/,
    /Refused\s*0/,
    /Nothing found\s*0/,
  ]);
  const first = row(page, "First Record");
  await expect(first).toContainText(
    "Would give where it is missing: 1991-09-24 · Grunge",
  );
  const link = first.getByRole("link", {
    name: "See “First Record (2011 edition)” on MusicBrainz",
  });
  await expect(link).toHaveAttribute(
    "href",
    "https://musicbrainz.org/release/1b022e01-4da6-387b-8658-8678046e4cef",
  );
  await expect(link).toHaveAttribute("rel", /noreferrer/);
  await expect(row(page, "Second Record")).toHaveCount(0);
  await expectNoWcagViolations(page);

  await page.getByRole("button", { name: "Accept: First Record" }).click();
  await expect(page.getByText("No album here.")).toBeVisible();
  await filters(page).filter({ hasText: "Applied" }).click();
  await expect(page).toHaveURL(/state=applied/);
  await expect(row(page, "First Record")).toContainText(
    "Fills what is missing with: 1991-09-24 · Grunge",
  );
  await page.getByRole("button", { name: "Undo: First Record" }).click();
  expect(enrichment.writes).toHaveLength(1);
  await page
    .getByRole("button", {
      name: /Click again to confirm — Undo: First Record/,
    })
    .click();
  await expect(page.getByText("No album here.")).toBeVisible();
  expect(enrichment.writes).toEqual([
    `POST ${ROOT}/albums/one/accept ${SHOWN}`,
    `POST ${ROOT}/albums/one/undo ${SHOWN}`,
  ]);
});

/**
 * An album that waits says why, and is refused or looked at again. One that
 * still shows what an earlier match gave is undone, not refused.
 */
test("says why an album waits", async ({ page }) => {
  enrichment.albums = [
    match("dated", "Older Record", {
      state: "pending",
      pending_reason: "dated_earlier",
      year: 1999,
    }),
    match("moved", "Changed Record", {
      state: "pending",
      pending_reason: "no_longer_confident",
      filled: true,
    }),
  ];
  await page.goto("/maintenance/musicbrainz?state=pending");
  await expect(row(page, "Older Record")).toContainText(
    "it may be another record of the same title",
  );
  const changed = row(page, "Changed Record");
  await expect(changed).toContainText("no longer fits this release as surely");
  await expect(changed.getByRole("button", { name: /^Refuse/ })).toHaveCount(0);
  await expect(changed.getByRole("button", { name: /^Undo/ })).toBeVisible();
  await page.getByRole("button", { name: "Refuse: Older Record" }).click();
  await expect(row(page, "Older Record")).toHaveCount(0);
  await page
    .getByRole("button", { name: "Look again: Changed Record" })
    .click();
  // Waiting for its pass, then done: the page follows on its own.
  await expect(
    page.getByText("Asked for. It starts once no scan is running."),
  ).toBeVisible();
  enrichment.queued = false;
  enrichment.undecided = 0;
  enrichment.albums = [match("moved", "Changed Record", { state: "pending" })];
  await expect(page.getByText("1 album compared.")).toBeVisible({
    timeout: 10_000,
  });
  await expect(changed.getByRole("button", { name: /^Refuse/ })).toBeVisible();
  expect(enrichment.writes).toEqual([
    `POST ${ROOT}/albums/dated/reject ${SHOWN}`,
    `POST ${ROOT}/albums/moved/retry`,
  ]);
});

/**
 * Every sure album at once, after a second click that says how many. They wait
 * for the server to take them one by one, and the page says so.
 */
test("accepts every sure album in two clicks", async ({ page }) => {
  enrichment.albums = [
    match("one", "First Record"),
    match("two", "Second Record"),
  ];
  await page.goto("/maintenance/musicbrainz");
  await page.getByRole("button", { name: "Accept all" }).click();
  expect(enrichment.writes).toEqual([]);
  await page.getByRole("button", { name: "Confirm: accept 2 albums" }).click();
  // Queued behind a scan, then at work, then cut short by an outage.
  await expect(
    page.getByText("Asked for. It starts once no scan is running."),
  ).toBeVisible();
  enrichment.queued = false;
  enrichment.running = true;
  await expect(page.getByText("2 accepted albums still to apply.")).toBeVisible(
    { timeout: 10_000 },
  );
  enrichment.running = false;
  enrichment.unreachable = true;
  await expect(
    page.getByText(
      "MusicBrainz did not answer. What is left will be asked about later.",
    ),
  ).toBeVisible({ timeout: 10_000 });
  await expect(page.getByRole("button", { name: "Compare now" })).toBeVisible();
  await expect(
    row(page, "First Record").getByText("Accepted, waiting its turn"),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: "Accept all" })).toHaveCount(0);
  expect(enrichment.writes).toEqual([
    `POST ${ROOT}/albums/accept-confident {"as_of":1700000000000}`,
  ]);
  await expectNoWcagViolations(page);
});

/**
 * What the first click said is what the second accepts: an album the pass has
 * found since is left for another time.
 */
test("accepts the albums that were counted when it was asked", async ({
  page,
}) => {
  const start = new Date("2026-01-01T00:00:00Z");
  await page.clock.install({ time: start });
  let readings = 0;
  page.on("request", (request) => {
    if (new URL(request.url()).pathname === ROOT) readings += 1;
  });
  enrichment.queued = true;
  enrichment.albums = [match("one", "First Record")];
  await page.goto("/maintenance/musicbrainz");
  const all = page.getByRole("button", { name: "Accept all" });
  await expect(all).toBeVisible();
  // Stopped from here on: the status is read every five seconds and the
  // button waits four, so where the first click falls between two readings
  // must not depend on how fast the browser is. By small steps, each with the
  // time an answer takes to come, since what is drawn waits on the clock too.
  await page.clock.pauseAt(new Date(start.getTime() + 60_000));
  const step = async () => {
    await page.clock.runFor(250);
    await page.waitForTimeout(40);
  };
  const before = readings;
  while (readings === before) await step();
  for (let quarter = 0; quarter < 12; quarter += 1) await step();
  await all.click();
  enrichment.albums = [
    match("one", "First Record"),
    match("two", "Second Record"),
  ];
  enrichment.confidentAsOf = 1_800_000_000_000;
  const sure = filters(page).first();
  for (let quarter = 0; quarter < 12; quarter += 1) await step();
  await expect(sure).toHaveText(/Sure\s*2/);
  await page
    .getByRole("button", { name: "Confirm: accept 1 album", exact: true })
    .click();
  await expect
    .poll(() => enrichment.writes)
    .toEqual([`POST ${ROOT}/albums/accept-confident {"as_of":1700000000000}`]);
});

/**
 * A pass can change what is shown of an album and leave every count as it was:
 * the list is read again all the same.
 */
test("follows an album that changes while the counts do not", async ({
  page,
}) => {
  enrichment.queued = true;
  enrichment.albums = [match("one", "First Record")];
  await page.goto("/maintenance/musicbrainz");
  const first = row(page, "First Record");
  await expect(first).toContainText("3 of 3 tracks matched");
  enrichment.albums = [match("one", "First Record", { paired_tracks: 2 })];
  await expect(first).toContainText("2 of 3 tracks matched", {
    timeout: 10_000,
  });
});

/** A refusal is said in words, and the page reads what is there now. */
test("says what the server refused", async ({ page }) => {
  enrichment.albums = [match("one", "First Record")];
  await page.goto("/maintenance/musicbrainz");
  const accept = page.getByRole("button", { name: "Accept: First Record" });
  for (const [status, code, words] of [
    [503, "service_unavailable", "MusicBrainz did not answer. Try again"],
    [409, "enrichment_unfit", "MusicBrainz no longer has this release"],
    [409, "enrichment_moved", "This album had changed meanwhile."],
  ] as const) {
    enrichment.refuseNext = { status, code };
    await accept.click();
    await expect(
      page.locator(".musicbrainz-page").getByRole("alert"),
    ).toContainText(words);
  }
  await accept.click();
  await expect(
    page.locator(".musicbrainz-page").getByRole("alert"),
  ).toHaveCount(0);
});

/**
 * The library is enrolled here, with what that sends said beside it, and an
 * operator who left the feature off is what the page says, with the box dead.
 */
test("enrols the library, and says when the server does not allow it", async ({
  page,
}) => {
  enrichment.enabled = false;
  await page.goto("/maintenance/musicbrainz");
  const box = page.getByRole("checkbox", {
    name: "Compare this library with MusicBrainz",
  });
  await expect(box).not.toBeChecked();
  await expect(page.getByText(/are sent to musicbrainz\.org/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Compare now" })).toHaveCount(
    0,
  );
  await box.click();
  await expect(box).toBeChecked();
  enrichment.queued = false;
  await page.getByRole("button", { name: "Compare now" }).click({
    timeout: 10_000,
  });
  await expect(
    page.getByText("Asked for. It starts once no scan is running."),
  ).toBeVisible();
  expect(enrichment.writes).toEqual([
    `PATCH ${ROOT} {"enabled":true}`,
    `POST ${ROOT}/run`,
  ]);

  enrichment.available = false;
  enrichment.enabled = false;
  await page.reload();
  await expect(box).toBeDisabled();
  await expect(page.getByText(/Turned off on this server/)).toBeVisible();
});

/** A listener is offered no such section, and its address says whose it is. */
test("is the owners' and managers' alone", async ({ page }) => {
  mock.libraries = [
    { ...library("library-1", "Ma musique"), role: "listener" },
  ];
  await page.goto("/maintenance/musicbrainz");
  await expect(
    page.getByText(/Only an owner or a manager of this library/),
  ).toBeVisible();
  await expect(
    page
      .getByRole("navigation", { name: "Maintenance sections" })
      .getByRole("link", { name: "MusicBrainz" }),
  ).toHaveCount(0);
});
