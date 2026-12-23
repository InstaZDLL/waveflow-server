// Maintenance › MusicBrainz › Artists (RFC-032 decision 5): what the server
// found for a library's artists. Nothing is accepted without someone looking.

import { expect, type Page, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { artistMatch, enrichment, match } from "./fixtures/enrichment";

test.beforeEach(resetAndMockApi);

const ROOT = "/api/v2/libraries/library-1/enrichment/artists";

/** What names the candidate that was shown. */
const SHOWN = '{"musicbrainz_id":"5b11f4ce-a62d-471e-81fc-a69a8278c7da"}';

const row = (page: Page, name: string) =>
  page.locator(".match-row").filter({ hasText: name });

const filters = (page: Page) =>
  page.getByRole("list", { name: "Matches" }).getByRole("link");

const kinds = (page: Page) =>
  page.getByRole("list", { name: "What is compared" }).getByRole("link");

/**
 * The artists are a list beside the albums'. A row says what tells the
 * candidate from its namesakes and where it comes from; one click accepts
 * it, and it is taken back in two.
 */
test("accepts an artist and takes it back", async ({ page }) => {
  enrichment.albums = [match("one", "First Record")];
  enrichment.artists = [
    artistMatch("nirvana", "Nirvana"),
    artistMatch("unknown", "Nobody Knows", {
      state: "no_match",
      candidate: null,
      score: null,
    }),
  ];
  await page.goto("/maintenance/musicbrainz");
  await expect(kinds(page)).toHaveText([/Albums\s*1/, /Artists\s*2/]);
  await kinds(page).filter({ hasText: "Artists" }).click();
  await expect(page).toHaveURL(/of=artists/);
  await expect(filters(page)).toHaveText([
    /To check\s*1/,
    /Accepted\s*0/,
    /Refused\s*0/,
    /Nothing found\s*1/,
  ]);
  const nirvana = row(page, "Nirvana");
  await expect(nirvana).toContainText(
    "90s US grunge band · Group · Aberdeen · 1987–1994",
  );
  await expect(nirvana).toContainText("Grunge · Alternative Rock");
  await expect(nirvana).toContainText("found by name alone · match 90%");
  const link = nirvana.getByRole("link", {
    name: "See “Nirvana” on MusicBrainz",
  });
  await expect(link).toHaveAttribute(
    "href",
    "https://musicbrainz.org/artist/5b11f4ce-a62d-471e-81fc-a69a8278c7da",
  );
  await expect(link).toHaveAttribute("rel", /noreferrer/);
  await expect(row(page, "Nobody Knows")).toHaveCount(0);
  await expectNoWcagViolations(page);

  await page.getByRole("button", { name: "Accept: Nirvana" }).click();
  await expect(page.getByText("No artist here.")).toBeVisible();
  await filters(page).filter({ hasText: "Accepted" }).click();
  await expect(page).toHaveURL(/state=accepted/);
  await expect(page).toHaveURL(/of=artists/);
  await page.getByRole("button", { name: "Undo: Nirvana" }).click();
  expect(enrichment.writes).toHaveLength(1);
  await page
    .getByRole("button", { name: /Click again to confirm — Undo: Nirvana/ })
    .click();
  await expect(page.getByText("No artist here.")).toBeVisible();
  await filters(page).filter({ hasText: "Refused" }).click();
  await expect(row(page, "Nirvana")).toBeVisible();
  expect(enrichment.writes).toEqual([
    `POST ${ROOT}/nirvana/accept ${SHOWN}`,
    `POST ${ROOT}/nirvana/undo ${SHOWN}`,
  ]);
});

/**
 * The artists a matched album vouches for, all at once, after a second click
 * that says how many. One found by name alone is left to be read.
 */
test("accepts the artists the albums vouch for in two clicks", async ({
  page,
}) => {
  enrichment.artists = [
    artistMatch("vouched", "Vouched Band", { album_evidence: 2, score: 1 }),
    artistMatch("tagged", "Tagged Band", {
      album_evidence: 1,
      named_by_files: true,
      score: 1,
    }),
    artistMatch("named", "Named Band"),
  ];
  await page.goto("/maintenance/musicbrainz?of=artists");
  await expect(row(page, "Vouched Band")).toContainText(
    "2 matched albums credit this artist",
  );
  await expect(row(page, "Tagged Band")).toContainText(
    "named by your files · 1 matched album credits this artist",
  );
  await page
    .getByRole("button", { name: "Accept those your albums vouch for" })
    .click();
  expect(enrichment.writes).toEqual([]);
  await page.getByRole("button", { name: "Confirm: accept 2 artists" }).click();
  await expect(row(page, "Vouched Band")).toHaveCount(0);
  await expect(row(page, "Named Band")).toBeVisible();
  await expect(
    page.getByRole("button", { name: "Accept those your albums vouch for" }),
  ).toHaveCount(0);
  // It names the two that were counted.
  expect(enrichment.writes).toEqual([
    `POST ${ROOT}/accept-credited {"token":"vouched@1700000000000,tagged@1700000000000"}`,
  ]);
});

/**
 * The page disarms when it sees the count move, and the server holds the
 * line for what the page has not seen yet: one artist swapped for another
 * under the same number, between a look at the status and the second click,
 * and nobody is accepted.
 */
test("accepts nobody when the artists are no longer the ones counted", async ({
  page,
}) => {
  enrichment.artists = [
    artistMatch("vouched", "Vouched Band", { album_evidence: 2, score: 1 }),
    artistMatch("tagged", "Tagged Band", { album_evidence: 1, score: 1 }),
  ];
  await page.goto("/maintenance/musicbrainz?of=artists");
  await page
    .getByRole("button", { name: "Accept those your albums vouch for" })
    .click();
  // Still two, and not the same two.
  enrichment.artists[1] = artistMatch("late", "Late Band", {
    album_evidence: 1,
    score: 1,
  });
  await page.getByRole("button", { name: "Confirm: accept 2 artists" }).click();

  await expect(page.locator(".musicbrainz-page").getByRole("alert")).toHaveText(
    "The artists your albums vouch for have changed meanwhile. Check the number, then confirm again.",
  );
  expect(enrichment.artists.map((artist) => artist.state)).toEqual([
    "pending",
    "pending",
  ]);
  await expect(row(page, "Late Band")).toBeVisible();
});

/**
 * The same swap, seen this time: the status is read again between the two
 * clicks, with the same number and other artists, and the confirmation is
 * taken back on that alone. Nothing is sent that was not confirmed.
 */
test("takes the confirmation back when the artists change under the same number", async ({
  page,
}) => {
  enrichment.artists = [
    artistMatch("vouched", "Vouched Band", { album_evidence: 2, score: 1 }),
    artistMatch("tagged", "Tagged Band", { album_evidence: 1, score: 1 }),
    artistMatch("named", "Named Band"),
  ];
  await page.goto("/maintenance/musicbrainz?of=artists");
  await page
    .getByRole("button", { name: "Accept those your albums vouch for" })
    .click();
  const armedAt = Date.now();
  await expect(
    page.getByRole("button", { name: "Confirm: accept 2 artists" }),
  ).toBeVisible();

  // Still two vouched for, and not the same two; refusing the third makes
  // the page read the status again, where two wait instead of three.
  enrichment.artists[1] = artistMatch("late", "Late Band", {
    album_evidence: 1,
    score: 1,
  });
  await page.getByRole("button", { name: "Refuse: Named Band" }).click();
  await expect(filters(page).filter({ hasText: "To check" })).toContainText(
    "2",
  );

  // Taken back by who is counted, not by the four seconds.
  await expect(
    page.getByRole("button", { name: "Accept those your albums vouch for" }),
  ).toBeVisible();
  expect(Date.now() - armedAt).toBeLessThan(3_500);
  expect(enrichment.writes).toHaveLength(1);
  expect(enrichment.writes[0]).not.toContain("accept-credited");
});

/**
 * Looking again names the row that was read. Decided of by someone else
 * since, the artist is not forgotten: the page says it moved, and shows it
 * as it is.
 */
test("looks again for the row that was read, and for no other", async ({
  page,
}) => {
  enrichment.artists = [artistMatch("nirvana", "Nirvana")];
  await page.goto("/maintenance/musicbrainz?of=artists");
  await expect(row(page, "Nirvana")).toBeVisible();
  // Someone accepts it elsewhere, after this page read it, and within the
  // millisecond: the moment alone would not tell.
  const [nirvana] = enrichment.artists;
  nirvana.state = "accepted";

  await page.getByRole("button", { name: "Look again: Nirvana" }).click();

  await expect(page.locator(".musicbrainz-page").getByRole("alert")).toHaveText(
    "This artist had changed meanwhile. Here it is as it is now. If its files have changed, look again.",
  );
  expect(enrichment.writes).toEqual([
    `POST ${ROOT}/nirvana/retry {"state":"pending","musicbrainz_id":"5b11f4ce-a62d-471e-81fc-a69a8278c7da","updated_at":1700000000000}`,
  ]);
  expect(enrichment.artists).toHaveLength(1);
  await page.goto("/maintenance/musicbrainz?of=artists&state=accepted");
  await expect(row(page, "Nirvana")).toBeVisible();
});

/**
 * The server accepts whoever is vouched for when it is asked. A pass that
 * vouches for more between the two clicks takes the confirmation back:
 * nobody accepts four on a button that said two.
 */
test("takes the confirmation back when the number moves under it", async ({
  page,
}) => {
  enrichment.artists = [
    artistMatch("vouched", "Vouched Band", { album_evidence: 2, score: 1 }),
    artistMatch("tagged", "Tagged Band", { album_evidence: 1, score: 1 }),
    artistMatch("named", "Named Band"),
  ];
  await page.goto("/maintenance/musicbrainz?of=artists");
  await page
    .getByRole("button", { name: "Accept those your albums vouch for" })
    .click();
  const armedAt = Date.now();
  await expect(
    page.getByRole("button", { name: "Confirm: accept 2 artists" }),
  ).toBeVisible();

  // A pass vouches for two more, and the page reads the status again: four
  // wait now, where three did.
  enrichment.artists.push(
    artistMatch("late", "Late Band", { album_evidence: 1, score: 1 }),
    artistMatch("later", "Later Band", { album_evidence: 1, score: 1 }),
  );
  await page.getByRole("button", { name: "Refuse: Named Band" }).click();
  await expect(filters(page).filter({ hasText: "To check" })).toContainText(
    "4",
  );

  // Taken back by the number, not by the four seconds the first click gave:
  // a run too slow to tell the two apart proves nothing, and fails.
  await expect(
    page.getByRole("button", { name: "Accept those your albums vouch for" }),
  ).toBeVisible();
  expect(Date.now() - armedAt).toBeLessThan(3_500);
  await expect(
    page.getByRole("button", { name: /^Confirm: accept/ }),
  ).toHaveCount(0);
  expect(enrichment.writes).toHaveLength(1);
  expect(enrichment.writes[0]).not.toContain("accept-credited");
});

/**
 * A refusal names the artist, the list is read again, and a library taken
 * out is offered nothing that asks MusicBrainz.
 */
test("says what became of an artist decided elsewhere", async ({ page }) => {
  enrichment.artists = [artistMatch("nirvana", "Nirvana")];
  await page.goto("/maintenance/musicbrainz?of=artists");
  enrichment.refuseNext = { status: 409, code: "enrichment_moved" };
  await page.getByRole("button", { name: "Accept: Nirvana" }).click();
  await expect(page.locator(".musicbrainz-page").getByRole("alert")).toHaveText(
    "This artist had changed meanwhile. Here it is as it is now. If its files have changed, look again.",
  );
  await expect(row(page, "Nirvana")).toBeVisible();

  await page
    .getByRole("checkbox", { name: "Compare this library with MusicBrainz" })
    .click();
  const nirvana = row(page, "Nirvana");
  await expect(nirvana.getByRole("button", { name: /^Refuse/ })).toBeVisible();
  await expect(nirvana.getByRole("button", { name: /^Accept/ })).toHaveCount(0);
  await expect(
    nirvana.getByRole("button", { name: /^Look again/ }),
  ).toHaveCount(0);
});

/** A state that is the albums' is not the artists': the list opens on its own. */
test("opens the artists on what waits whatever the address says", async ({
  page,
}) => {
  enrichment.artists = [artistMatch("nirvana", "Nirvana")];
  await page.goto("/maintenance/musicbrainz?of=artists&state=confident");
  await expect(filters(page).filter({ hasText: "To check" })).toHaveAttribute(
    "aria-current",
    "page",
  );
  await expect(row(page, "Nirvana")).toBeVisible();
});
