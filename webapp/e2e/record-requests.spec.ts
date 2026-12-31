// Asking a library for a record it does not have, and following the request
// (RFC-033): the section a search ends with, and the page "My requests".

import { expect, type Page, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { albums, song } from "./fixtures/catalogue";
import { jobs, memberRequest, release } from "./fixtures/jobs";

test.beforeEach(resetAndMockApi);

const POST_GROUP = "11111111-1111-4111-8111-111111111111";
const OTHER_POST_GROUP = "22222222-2222-4222-8222-222222222222";
const HOMOGENIC_GROUP = "33333333-3333-4333-8333-333333333333";

/** An edition of a record, as MusicBrainz lists it. */
function edition(
  mbid: string,
  group: string,
  title: string,
  artist: string,
  year: string,
) {
  const listed = release(mbid, group, title, year, 11);
  return {
    ...listed,
    artist,
    release_group: {
      ...listed.release_group,
      title,
      first_release_date: year,
    },
  };
}

/**
 * A library that takes requests, and a MusicBrainz that knows three records:
 * Post by Björk in two editions, another Post by somebody else, Homogenic.
 */
function offering(online = true) {
  jobs.offered = [{ kind: "acquire.release", worker_online: online }];
  jobs.releases = [
    edition(
      "aaaaaaaa-0000-4000-8000-000000000001",
      POST_GROUP,
      "Post",
      "Björk",
      "1995",
    ),
    edition(
      "aaaaaaaa-0000-4000-8000-000000000002",
      POST_GROUP,
      "Post",
      "Björk",
      "1995",
    ),
    edition(
      "aaaaaaaa-0000-4000-8000-000000000003",
      OTHER_POST_GROUP,
      "Post",
      "Paul Kelly",
      "1985",
    ),
    edition(
      "aaaaaaaa-0000-4000-8000-000000000004",
      HOMOGENIC_GROUP,
      "Homogenic",
      "Björk",
      "1997",
    ),
  ];
}

/** The section a search ends with, once the library has answered `needle`. */
async function searched(page: Page, needle: string) {
  await page.goto("/search");
  await page.getByRole("textbox", { name: "Search query" }).fill(needle);
  const section = page.locator(".record-requests");
  await expect(
    section.getByRole("heading", { name: "Not in your library?" }),
  ).toBeVisible();
  return section;
}

/** How often the older requests are read again while cards show them. */
const OLDER_REFRESH_MS = 60_000;

/** How many times the library was asked what it holds, not by the page. */
const holdingsAsked = () =>
  jobs.librarySearches.filter(
    (search) => new URLSearchParams(search).get("limit") === "500",
  ).length;

/** How often the member's latest requests are read again. */
const REQUESTS_REFRESH_MS = 15_000;

/** How long a request is waited for before it is given up. */
const REQUEST_WAIT_MS = 30_000;

const LOOK = "Look on MusicBrainz";
const SET_ASIDE =
  "1 record looks like one the library already has and is not listed.";

/**
 * A search ends, where the library takes requests, with the records it does
 * not have. MusicBrainz is asked on a click, for a record by its title: the
 * library's own needle is where that title starts. A record the library
 * holds is set aside, and said to be; one that is asked for says so on its
 * card and can no longer be asked for.
 */
test("asks the library for a record it does not have", async ({
  page,
}, testInfo) => {
  offering();
  jobs.found = { artists: [], albums: [albums[0]], songs: [] };
  const section = await searched(page, "post");
  // The rail holds the page that follows the requests; a phone keeps it in
  // the sheet behind "More".
  if (testInfo.project.name === "desktop") {
    await expect(
      page.getByRole("navigation").getByRole("link", { name: "My requests" }),
    ).toBeVisible();
  }
  // Nothing is asked of MusicBrainz until somebody asks.
  const title = section.getByRole("textbox", { name: "Title of the record" });
  await expect(title).toHaveValue("post");
  expect(jobs.searches).toEqual([]);

  await section.getByRole("button", { name: LOOK }).click();
  const cards = section.getByRole("listitem");
  // Björk's Post is the library's already, two editions of it or not.
  await expect(cards).toHaveCount(1);
  await expect(cards).toContainText("Paul Kelly · 1985 · Album");
  await expect(section.getByText(SET_ASIDE)).toBeVisible();
  expect(jobs.searches).toHaveLength(1);
  const asked = new URLSearchParams(jobs.searches[0]);
  expect(asked.get("q")).toBe("post");
  expect(asked.get("artist")).toBeNull();
  expect(asked.get("release_group")).toBeNull();
  await expectNoWcagViolations(page);

  await section
    .getByRole("button", { name: "Request: Post — Paul Kelly" })
    .click();
  const dialog = page.getByRole("dialog", { name: "Ask for Post" });
  await dialog
    .getByRole("textbox", { name: "A note for whoever decides" })
    .fill("The 1985 pressing, if there is a choice");
  await expectNoWcagViolations(page);
  await dialog.getByRole("button", { name: "Send the request" }).click();
  await expect(dialog).toHaveCount(0);
  expect(jobs.writes).toEqual([
    `POST /api/v2/requests ${JSON.stringify({
      library_id: "library-1",
      kind: "acquire.release",
      release_group_mbid: OTHER_POST_GROUP,
      title: "Post",
      artist: "Paul Kelly",
      note: "The 1985 pressing, if there is a choice",
    })}`,
  ]);
  await expect(cards).toContainText("Awaiting approval");
  await expect(cards.getByRole("button")).toHaveCount(0);

  // The names are what set a record aside, and names can be wrong: it is
  // listed all the same when asked.
  await section.getByRole("button", { name: "List them anyway" }).click();
  await expect(cards).toHaveCount(2);
  await expect(
    section.getByRole("button", { name: "Request: Post — Björk" }),
  ).toBeVisible();
  // Nothing more was asked of MusicBrainz for any of it.
  expect(jobs.searches).toHaveLength(1);

  // The page that follows the request is one link away.
  await section.getByRole("link", { name: "See my requests" }).click();
  await expect(
    page.getByRole("heading", { name: "My requests", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("listitem").filter({ hasText: "Paul Kelly" }),
  ).toContainText("Your note: The 1985 pressing, if there is a choice");
});

/**
 * The artist narrows the question, and MusicBrainz is asked each question
 * once, on its button. Another search of the library starts the section
 * over. A request that ended can be made again; one under way cannot.
 */
test("narrows by artist, asks only when asked, and offers a record again once a request ended", async ({
  page,
}) => {
  offering();
  jobs.mine = [
    memberRequest("refused", "Post", "refused", {
      release_group_mbid: OTHER_POST_GROUP,
    }),
    memberRequest("fetching", "Post", "claimed", {
      release_group_mbid: POST_GROUP,
    }),
  ];
  const section = await searched(page, "post");
  const look = section.getByRole("button", { name: LOOK });
  await look.click();
  const cards = section.getByRole("listitem");
  const bjork = cards.filter({ hasText: "Björk" });
  const kelly = cards.filter({ hasText: "Paul Kelly" });
  await expect(bjork).toContainText("Being fetched");
  await expect(bjork.getByRole("button")).toHaveCount(0);
  await expect(kelly).toContainText("Refused");
  await expect(
    kelly.getByRole("button", { name: "Request: Post — Paul Kelly" }),
  ).toBeVisible();

  // Asked again, the same question reads the library again and not
  // MusicBrainz, whose answer is kept.
  const held = holdingsAsked();
  await look.click();
  await expect.poll(holdingsAsked).toBe(held + 1);
  await expect(cards).toHaveCount(2);
  expect(jobs.searches).toHaveLength(1);
  await section
    .getByRole("textbox", { name: "Artist (optional)" })
    .fill("paul kelly");
  await look.click();
  await expect(cards).toHaveCount(1);
  await expect(kelly).toBeVisible();
  expect(jobs.searches).toHaveLength(2);
  expect(new URLSearchParams(jobs.searches[1]).get("artist")).toBe(
    "paul kelly",
  );

  const needle = page.getByRole("textbox", { name: "Search query" });
  const title = section.getByRole("textbox", { name: "Title of the record" });
  await needle.fill("homogenic");
  await expect(title).toHaveValue("homogenic");
  await expect(
    section.getByRole("textbox", { name: "Artist (optional)" }),
  ).toHaveValue("");
  await expect(cards).toHaveCount(0);
  expect(jobs.searches).toHaveLength(2);

  // Back to a search the page still holds the answer of: the section starts
  // over all the same, and what was listed for another search is gone.
  await look.click();
  await expect(cards).toHaveCount(1);
  await needle.fill("post");
  await expect(title).toHaveValue("post");
  await expect(cards).toHaveCount(0);
});

/**
 * The title MusicBrainz is asked is the member's to change, and what the
 * library holds is asked of the library for that title: a record it has is
 * set aside though the page above searched for something else.
 */
test("sets aside what the library holds under the title that was asked", async ({
  page,
}) => {
  offering();
  jobs.found = { artists: [], albums: [albums[0]], songs: [] };
  const section = await searched(page, "homogenic");
  await section
    .getByRole("textbox", { name: "Title of the record" })
    .fill("post");
  await section.getByRole("button", { name: LOOK }).click();
  const cards = section.getByRole("listitem");
  await expect(cards).toHaveCount(1);
  await expect(cards).toContainText("Paul Kelly");
  await expect(section.getByText(SET_ASIDE)).toBeVisible();
});

/**
 * A star given to a track under the search tells the cache the catalogue
 * changed, and every question on screen is read again. MusicBrainz is not
 * one of them: it is asked by a click and by nothing else.
 */
test("does not ask MusicBrainz again when a track is starred", async ({
  page,
}) => {
  offering();
  jobs.found = {
    artists: [],
    albums: [],
    songs: [song(1, "Hidden Place", 0, false)],
  };
  await page.route("**/api/v2/favorites/**", (route) =>
    route.fulfill({ status: 204 }),
  );
  const section = await searched(page, "hidden place");
  await section.getByRole("button", { name: LOOK }).click();
  await expect(
    section.getByText(
      "MusicBrainz lists nothing for this search that the library does not already have.",
    ),
  ).toBeVisible();
  expect(jobs.searches).toHaveLength(1);

  const again = page.waitForResponse((answer) =>
    answer.url().includes("/api/v2/search?"),
  );
  await page
    .getByRole("button", { name: "Add favourite: Hidden Place" })
    .click();
  // The library's own search was read again, which is when anything else
  // on screen would have been.
  await again;
  await expect(section.getByRole("status")).toHaveCount(0);
  expect(jobs.searches).toHaveLength(1);

  // Nor when the same question is looked again, though the star told the
  // cache that every answer was old: the one on screen is kept, and the
  // library alone is asked.
  const held = holdingsAsked();
  await section.getByRole("button", { name: LOOK }).click();
  await expect.poll(holdingsAsked).toBe(held + 1);
  await expect(section.getByRole("status")).toHaveCount(0);
  expect(jobs.searches).toHaveLength(1);
});

/**
 * The member's requests come a hundred at a time, the newest first, and a
 * request still waiting can be older than a hundred that ended. Its record
 * says so all the same, and is not offered as if nobody had asked.
 */
test("says what became of a request older than a hundred others", async ({
  page,
}) => {
  offering();
  const old = memberRequest("old", "Post", "pending", {
    release_group_mbid: OTHER_POST_GROUP,
  });
  jobs.mine = [
    ...Array.from({ length: 100 }, (_, at) =>
      memberRequest(`ended-${at}`, `Ended ${at}`, "refused"),
    ),
    old,
  ];
  await page.clock.install();
  // The older requests are still on their way when the member looks.
  let arrive = () => {};
  jobs.olderRequestsHeld = new Promise<void>((resolve) => {
    arrive = resolve;
  });
  const section = await searched(page, "post");
  await section.getByRole("button", { name: LOOK }).click();
  const cards = section.getByRole("listitem");
  const kelly = cards.filter({ hasText: "Paul Kelly" });
  // Until every request has been read no record is listed, since any of
  // them may be asked for already, or delivered.
  await expect(section.getByRole("status")).toBeVisible();
  await expect.poll(() => jobs.searches.length).toBe(1);
  await expect(cards).toHaveCount(0);

  arrive();
  await expect(cards).toHaveCount(2);
  await expect(kelly).toContainText("Awaiting approval");
  await expect(kelly.getByRole("button")).toHaveCount(0);
  // The other record, which nobody asked for, is offered now that is known.
  await expect(
    section.getByRole("button", { name: "Request: Post — Björk" }),
  ).toBeVisible();

  // Refused meanwhile: the older requests are read again while their cards
  // are shown, and the record can be asked for once more.
  old.job.state = "refused";
  await page.clock.fastForward(OLDER_REFRESH_MS);
  await expect(kelly).toContainText("Refused");
  await expect(
    kelly.getByRole("button", { name: "Request: Post — Paul Kelly" }),
  ).toBeVisible();
});

/**
 * What a library offers follows from its policy and from what its workers
 * are granted. Changed from this client, the music's rail says so as soon as
 * it is back, without the page being read again.
 */
test("puts the way to requests in the rail once the library takes them", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "the rail is the desktop's");
  await page.goto("/maintenance/requests");
  const entry = page
    .getByRole("navigation")
    .getByRole("link", { name: "My requests" });
  const policy = page.getByRole("combobox", {
    name: "Albums and other releases",
  });
  await expect(policy).toHaveValue("off");
  // The server offers the kind from now on, as it would once the policy
  // is set.
  jobs.offered = [{ kind: "acquire.release", worker_online: true }];
  await policy.selectOption("manual");
  await page.getByRole("link", { name: "Back to the music" }).click();
  await expect(entry).toBeVisible();
});

/**
 * The same, while the rail's first reading of what is offered is still on
 * its way: asked before the change, its answer is the old one, and it is
 * given up rather than waited for.
 */
test("does not keep an answer asked before the library changed", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "the rail is the desktop's");
  let answer = () => {};
  jobs.capabilitiesHeld = new Promise<void>((resolve) => {
    answer = resolve;
  });
  await page.goto("/maintenance/requests");
  const entry = page
    .getByRole("navigation")
    .getByRole("link", { name: "My requests" });
  const policy = page.getByRole("combobox", {
    name: "Albums and other releases",
  });
  await expect(policy).toHaveValue("off");
  // The first reading has been asked, and its answer says nothing is
  // offered: it waits.
  await expect.poll(() => jobs.capabilitiesTaken).toBe(true);
  jobs.offered = [{ kind: "acquire.release", worker_online: true }];
  await policy.selectOption("manual");
  await expect(policy).toHaveValue("manual");
  await page.getByRole("link", { name: "Back to the music" }).click();
  // The entry is there while that reading is still out: it was not waited
  // for.
  await expect(entry).toBeVisible();
  // And once its answer has left the server, the old one changes nothing.
  answer();
  await expect.poll(() => jobs.capabilitiesAnswered).toBe(true);
  await expect(entry).toBeVisible();
});

/**
 * What the library holds is asked of the library the member is in: a record
 * another library of theirs has is not this one's, and is offered.
 */
test("does not take another library's record for this one's", async ({
  page,
}) => {
  offering();
  jobs.found = {
    artists: [],
    albums: [{ ...albums[0], library_id: "library-2" }],
    songs: [],
  };
  const section = await searched(page, "post");
  await section.getByRole("button", { name: LOOK }).click();
  await expect(section.getByRole("listitem")).toHaveCount(2);
  await expect(
    section.getByRole("button", { name: "Request: Post — Björk" }),
  ).toBeVisible();
  await expect(section.getByText(SET_ASIDE)).toHaveCount(0);
  expect(
    jobs.librarySearches.every(
      (asked) => new URLSearchParams(asked).get("library_id") === "library-1",
    ),
  ).toBe(true);
});

/**
 * A library that cannot say what it holds sets nothing aside, and the
 * section says so. Looking again asks the library and not MusicBrainz,
 * whose answer is still held.
 */
test("says when the library could not be asked, and asks it again", async ({
  page,
}) => {
  offering();
  jobs.found = { artists: [], albums: [albums[0]], songs: [] };
  jobs.holdingsDown = true;
  const section = await searched(page, "post");
  const look = section.getByRole("button", { name: LOOK });
  await look.click();
  await expect(section.getByRole("alert")).toHaveText(
    "The library could not be asked what it already holds, so nothing is set aside. Look again to ask it.",
  );
  await expect(section.getByRole("listitem")).toHaveCount(2);

  jobs.holdingsDown = false;
  await look.click();
  await expect(section.getByText(SET_ASIDE)).toBeVisible();
  await expect(section.getByRole("listitem")).toHaveCount(1);
  await expect(section.getByRole("alert")).toHaveCount(0);
  expect(jobs.searches).toHaveLength(1);
});

/**
 * Under a common title the library answers as many albums as it gives at
 * once, and the one that matters may come after them. The records that
 * answer does not show are asked for again by their own title and artist.
 */
test("finds a record the library holds past what one answer lists", async ({
  page,
}) => {
  offering();
  jobs.found = {
    artists: [],
    albums: [
      ...Array.from({ length: 500 }, (_, at) => ({
        ...albums[0],
        id: `other-${at}`,
        artist: `Somebody ${at}`,
      })),
      albums[0],
    ],
    songs: [],
  };
  const section = await searched(page, "post");
  await section.getByRole("button", { name: LOOK }).click();
  const cards = section.getByRole("listitem");
  await expect(cards).toHaveCount(1);
  await expect(cards).toContainText("Paul Kelly");
  await expect(section.getByText(SET_ASIDE)).toBeVisible();
  const asked = jobs.librarySearches.map((search) =>
    new URLSearchParams(search).get("q"),
  );
  expect(asked).toContain("Post Björk");
  expect(asked).toContain("Post Paul Kelly");
});

/**
 * The library's index knows letters and digits, and the "&" of a title or
 * of a credit is in no row of it. The server leaves such a word out of what
 * it asks its index, so the library is asked the name as it is written and
 * still finds the record it holds.
 */
test("asks the library for a name as written, signs and all", async ({
  page,
}) => {
  offering();
  jobs.releases = [
    edition(
      "aaaaaaaa-0000-4000-8000-000000000005",
      HOMOGENIC_GROUP,
      "Me & You",
      "Simon & Garfunkel",
      "1970",
    ),
  ];
  const held = { ...albums[0], title: "Me & You" };
  jobs.found = {
    artists: [],
    albums: [
      ...Array.from({ length: 500 }, (_, at) => ({
        ...held,
        id: `other-${at}`,
        artist: `Somebody ${at}`,
      })),
      { ...held, id: "ours", artist: "Simon & Garfunkel" },
    ],
    songs: [],
  };
  const section = await searched(page, "me & you");
  await section.getByRole("button", { name: LOOK }).click();
  await expect(section.getByText(SET_ASIDE)).toBeVisible();
  await expect(section.getByRole("listitem")).toHaveCount(0);
  const asked = jobs.librarySearches.map((search) =>
    new URLSearchParams(search).get("q"),
  );
  expect(asked).toContain("me & you");
  expect(asked).toContain("Me & You Simon & Garfunkel");
});

/**
 * A record delivered while its card is shown is not offered: what the
 * library answered is older than the delivery, whether the request was
 * seen under way or was made elsewhere and delivered between two readings.
 * Looking again reads the library again, at once and without MusicBrainz:
 * the record it holds is set aside, and the one it does not hold, delivered
 * before that look, is offered again.
 */
test("does not offer a record delivered since the library was asked", async ({
  page,
}) => {
  offering();
  const fetched = memberRequest("fetched", "Post", "claimed", {
    release_group_mbid: OTHER_POST_GROUP,
  });
  jobs.mine = [fetched];
  await page.clock.install();
  const section = await searched(page, "post");
  const look = section.getByRole("button", { name: LOOK });
  await look.click();
  const cards = section.getByRole("listitem");
  const kelly = cards.filter({ hasText: "Paul Kelly" });
  const bjork = cards.filter({ hasText: "Björk" });
  await expect(kelly).toContainText("Being fetched");
  await expect(bjork.getByRole("button")).toBeVisible();

  fetched.job.state = "succeeded";
  jobs.mine = [
    memberRequest("elsewhere", "Post", "succeeded", {
      release_group_mbid: POST_GROUP,
    }),
    fetched,
  ];
  jobs.found = { artists: [], albums: [albums[0]], songs: [] };
  await page.clock.fastForward(REQUESTS_REFRESH_MS);
  await expect(kelly).toContainText("Added to the library");
  await expect(bjork).toContainText("Added to the library");
  await expect(cards.getByRole("button")).toHaveCount(0);

  // A look that cannot ask the library knows no more than before: the two
  // records stay delivered since it was last read, and are not offered.
  jobs.holdingsDown = true;
  await look.click();
  await expect(section.getByRole("alert")).toBeVisible();
  await expect(cards).toHaveCount(2);
  await expect(cards.getByRole("button")).toHaveCount(0);
  jobs.holdingsDown = false;

  await look.click();
  await expect(section.getByText(SET_ASIDE)).toBeVisible();
  await expect(cards).toHaveCount(1);
  await expect(
    kelly.getByRole("button", { name: "Request: Post — Paul Kelly" }),
  ).toBeVisible();
  expect(jobs.searches).toHaveLength(1);
});

/**
 * The same where the first look could not ask the library: a record asked
 * for from its card and delivered since is not offered again.
 */
test("does not offer a record delivered since a look that could not ask the library", async ({
  page,
}) => {
  offering();
  jobs.holdingsDown = true;
  await page.clock.install();
  const section = await searched(page, "homogenic");
  await section.getByRole("button", { name: LOOK }).click();
  const card = section.getByRole("listitem");
  await card
    .getByRole("button", { name: "Request: Homogenic — Björk" })
    .click();
  await page
    .getByRole("dialog", { name: "Ask for Homogenic" })
    .getByRole("button", { name: "Send the request" })
    .click();
  await expect(card).toContainText("Awaiting approval");

  jobs.mine[0].job.state = "succeeded";
  await page.clock.fastForward(REQUESTS_REFRESH_MS);
  await expect(card).toContainText("Added to the library");
  await expect(card.getByRole("button")).toHaveCount(0);
});

/**
 * A record that was delivered and is listed again, because the library no
 * longer holds it, can be asked for again: what stops a request is one
 * still under way.
 */
test("offers again a record that was delivered and is gone", async ({
  page,
}) => {
  offering();
  jobs.mine = [
    memberRequest("delivered", "Homogenic", "succeeded", {
      release_group_mbid: HOMOGENIC_GROUP,
    }),
  ];
  const section = await searched(page, "homogenic");
  await section.getByRole("button", { name: LOOK }).click();
  const card = section.getByRole("listitem");
  await expect(card).toContainText("Added to the library");
  await expect(
    card.getByRole("button", { name: "Request: Homogenic — Björk" }),
  ).toBeVisible();
});

/**
 * While a request is on its way its dialog stays: closed, it would look
 * given up though the server may take it. Cancel, Escape and the backdrop
 * wait for the answer. Escape is pressed twice: a browser lets a page
 * refuse it once, and closes the dialog at the next.
 */
test("keeps the dialog while its request is on its way", async ({ page }) => {
  offering();
  let answer = () => {};
  jobs.requestHeld = new Promise<void>((resolve) => {
    answer = resolve;
  });
  const section = await searched(page, "homogenic");
  await section.getByRole("button", { name: LOOK }).click();
  await section
    .getByRole("button", { name: "Request: Homogenic — Björk" })
    .click();
  const dialog = page.getByRole("dialog", { name: "Ask for Homogenic" });
  // How often the dialog was closed under the member, whoever opened it
  // again: the first Escape is refused, and closes nothing.
  await dialog.evaluate((node) => {
    node.addEventListener("close", () => {
      node.dataset.closed = String(Number(node.dataset.closed ?? 0) + 1);
    });
  });
  await dialog.getByRole("button", { name: "Send the request" }).click();
  await expect(dialog.getByRole("button", { name: "Cancel" })).toBeDisabled();
  await page.keyboard.press("Escape");
  expect(await dialog.getAttribute("data-closed")).toBeNull();
  await page.keyboard.press("Escape");
  await expect(dialog.getByRole("button", { name: "Cancel" })).toBeDisabled();
  await page.mouse.click(5, 5);
  await expect(dialog).toBeVisible();
  // However a browser closes it under the member, it comes back.
  await dialog.evaluate((node: HTMLDialogElement) => node.close());
  await expect(dialog.getByRole("button", { name: "Cancel" })).toBeDisabled();
  expect(jobs.mine).toEqual([]);

  answer();
  await expect(dialog).toHaveCount(0);
  await expect(section.getByRole("listitem")).toContainText(
    "Awaiting approval",
  );
});

/**
 * The dialog cannot be left while its request is on its way, so that wait
 * has an end. Past it the dialog says that the server did not answer and
 * may have taken the request, and can be closed; the list says so when it
 * has.
 */
test("gives up a request the server does not answer", async ({ page }) => {
  offering();
  let answer = () => {};
  jobs.requestHeld = new Promise<void>((resolve) => {
    answer = resolve;
  });
  await page.clock.install();
  const section = await searched(page, "homogenic");
  await section.getByRole("button", { name: LOOK }).click();
  await section
    .getByRole("button", { name: "Request: Homogenic — Björk" })
    .click();
  const dialog = page.getByRole("dialog", { name: "Ask for Homogenic" });
  await dialog.getByRole("button", { name: "Send the request" }).click();
  const cancel = dialog.getByRole("button", { name: "Cancel" });
  await expect(cancel).toBeDisabled();
  await page.clock.fastForward(REQUEST_WAIT_MS);
  await expect(dialog.getByRole("alert")).toHaveText(
    "The server did not answer in time, and the request may have been taken. Check your requests before sending it again.",
  );
  await cancel.click();
  await expect(dialog).toHaveCount(0);

  answer();
  await expect.poll(() => jobs.mine.length).toBe(1);
  await page.clock.fastForward(REQUESTS_REFRESH_MS);
  await expect(section.getByRole("listitem")).toContainText(
    "Awaiting approval",
  );
});

/**
 * Why a request was not taken is said in the dialog, which stays: the
 * library turned requests off, the member has as many as one may, or this
 * record is already asked for.
 */
test("says why a request was not taken", async ({ page }) => {
  offering();
  const section = await searched(page, "homogenic");
  await section.getByRole("button", { name: LOOK }).click();
  await section
    .getByRole("button", { name: "Request: Homogenic — Björk" })
    .click();
  const dialog = page.getByRole("dialog", { name: "Ask for Homogenic" });
  const send = dialog.getByRole("button", { name: "Send the request" });
  for (const [refusal, said] of [
    [
      { status: 409, code: "job_kind_off" },
      "This library no longer takes requests.",
    ],
    [
      { status: 429, code: "request_limit_reached" },
      "You have as many requests under way in this library as one may. Wait for some to end, or withdraw one.",
    ],
    [
      { status: 409, code: "conflict" },
      "You have already asked for this record.",
    ],
    [{ status: 500, code: "internal" }, "The request could not be sent."],
  ] as const) {
    jobs.refuseRequest = refusal;
    await send.click();
    await expect(dialog.getByRole("alert")).toHaveText(said);
  }
  expect(jobs.mine).toEqual([]);
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(dialog).toHaveCount(0);
});

/**
 * A request made while no worker is online waits, and the section says so.
 * MusicBrainz out of reach is said too, and the button asks again.
 */
test("says when no worker is online and when MusicBrainz cannot be asked", async ({
  page,
}) => {
  offering(false);
  jobs.catalogueDown = true;
  const section = await searched(page, "post");
  await expect(
    section.getByText(
      "No worker is online right now: a request waits until one is.",
    ),
  ).toBeVisible();
  const look = section.getByRole("button", { name: LOOK });
  await look.click();
  await expect(section.getByRole("alert")).toHaveText(
    "MusicBrainz cannot be asked right now. Try again in a moment.",
  );

  // The same question, asked again since it was not answered.
  jobs.catalogueDown = false;
  await look.click();
  await expect(section.getByRole("listitem")).toHaveCount(2);
  await expect(section.getByRole("alert")).toHaveCount(0);
  expect(jobs.searches).toHaveLength(1);
});

/**
 * Where the library takes no request, or no worker could fetch one, nothing
 * is offered: no section under a search, no entry in the rail, and nothing
 * asked of MusicBrainz.
 */
test("offers nothing where the library takes no request", async ({ page }) => {
  jobs.found = { artists: [], albums: [albums[0]], songs: [] };
  await page.goto("/search");
  await page.getByRole("textbox", { name: "Search query" }).fill("post");
  await expect(page.getByRole("link", { name: "Post" })).toBeVisible();
  await expect(page.locator(".record-requests")).toHaveCount(0);
  await expect(page.getByRole("link", { name: "My requests" })).toHaveCount(0);
  expect(jobs.searches).toEqual([]);
});

/**
 * The page a member follows their requests on: each says where it stands in
 * their words, what was delivered, and why it ended. One still under way is
 * withdrawn in two clicks.
 */
test("follows each request, and withdraws one", async ({ page }) => {
  offering();
  jobs.mine = [
    memberRequest("waiting", "Waiting Record", "pending", {
      note: "For the road trip",
    }),
    memberRequest("fetching", "Fetched Record", "claimed", {
      job: {
        id: "fetching-job",
        state: "claimed",
        release_mbid: null,
        phase: "downloading",
        error_code: null,
        delivery: null,
      },
    }),
    memberRequest("partial", "Partial Record", "succeeded", {
      job: {
        id: "partial-job",
        state: "succeeded",
        release_mbid: null,
        phase: null,
        error_code: null,
        delivery: {
          delivered: 2,
          total: 3,
          missing: [
            {
              track_mbid: "track-3",
              recording_mbid: null,
              disc: 1,
              position: 3,
              title: "The Missing One",
              length_ms: null,
            },
          ],
          files: [],
        },
      },
    }),
    memberRequest("lost", "Lost Record", "not_found", {
      job: {
        id: "lost-job",
        state: "not_found",
        release_mbid: null,
        phase: null,
        error_code: "unavailable",
        delivery: null,
      },
    }),
    // Withdrawn, while its job went on for somebody else who asked.
    memberRequest("gone", "Withdrawn Record", "succeeded", {
      withdrawn_at: 1_700_000_100_000,
      job: {
        id: "gone-job",
        state: "succeeded",
        release_mbid: null,
        phase: null,
        error_code: null,
        delivery: { delivered: 9, total: 9, missing: [], files: [] },
      },
    }),
  ];
  await page.goto("/my-requests");
  await expect(
    page.getByRole("heading", { name: "My requests", exact: true }),
  ).toBeVisible();
  const rows = page.locator(".my-requests").getByRole("listitem");
  const row = (title: string) => rows.filter({ hasText: title });
  await expect(row("Waiting Record")).toContainText("Awaiting approval");
  await expect(row("Waiting Record")).toContainText(
    "Your note: For the road trip",
  );
  await expect(row("Fetched Record")).toContainText("Being fetched");
  await expect(row("Fetched Record")).toContainText("downloading");
  await expect(row("Partial Record")).toContainText("Added to the library");
  await expect(row("Partial Record")).toContainText("2 of 3 tracks delivered");
  await expect(row("Lost Record")).toContainText("Not found");
  await expect(row("Lost Record")).toContainText(
    "The worker could not find it.",
  );
  await expect(row("Withdrawn Record")).toContainText("Withdrawn");
  // What its job delivered to the others is not this request's to say.
  await expect(row("Withdrawn Record")).not.toContainText("delivered");
  await expect(row("Withdrawn Record")).not.toContainText(
    "Added to the library",
  );
  // Only what is still under way can be taken back.
  await expect(rows.getByRole("button")).toHaveCount(2);
  await expectNoWcagViolations(page);

  const withdraw = row("Waiting Record").getByRole("button");
  await withdraw.click();
  await expect(withdraw).toHaveText("Click again to confirm");
  expect(jobs.writes).toEqual([]);
  await withdraw.click();
  await expect(row("Waiting Record")).toContainText("Withdrawn");
  await expect(row("Waiting Record").getByRole("button")).toHaveCount(0);
  expect(jobs.writes).toEqual(["DELETE /api/v2/requests/waiting"]);
});

/** Nothing asked yet is said, with the way to ask. */
test("says when nothing has been asked for", async ({ page }) => {
  await page.goto("/my-requests");
  await expect(
    page.getByText("You have not asked for anything yet."),
  ).toBeVisible();
  await page.getByRole("link", { name: "Search for a record" }).click();
  await expect(
    page.getByRole("textbox", { name: "Search query" }),
  ).toBeVisible();
});

/**
 * Somebody who asked before keeps the way to what they asked, in a library
 * that takes no request any more.
 */
test("keeps the way to its requests for somebody who asked before", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "the rail is the desktop's");
  jobs.mine = [memberRequest("old", "Old Record", "succeeded")];
  await page.goto("/albums");
  await page
    .getByRole("navigation")
    .getByRole("link", { name: "My requests" })
    .click();
  await expect(
    page.locator(".my-requests").getByRole("listitem"),
  ).toContainText("Old Record");
});
