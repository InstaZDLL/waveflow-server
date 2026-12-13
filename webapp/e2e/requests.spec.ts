// Maintenance › Requests (RFC-033): what members ask a library for, decided
// by its owners and managers.

import { expect, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { library, session } from "./fixtures/catalogue";
import {
  DELUXE,
  ELSEWHERE,
  fetcher,
  GROUP,
  jobs,
  pendingJob,
  STANDARD,
} from "./fixtures/jobs";
import { mock } from "./fixtures/state";

test.beforeEach(resetAndMockApi);

/** A release MusicBrainz does not list. */
const UNKNOWN = "9f1c2b7e-5a4d-4c3b-8e2f-0a1b2c3d4e5f";

/** How often the lists are read again while they are on screen. */
const ONE_REFRESH_MS = 15_000;

/**
 * The two settings a library changes once: whether records can be asked for,
 * and what each worker may do in it. Each choice reaches the server once, as
 * the whole of what it replaces, and the screen says what the server answered.
 */
test("turns requests on and grants a worker", async ({ page }) => {
  jobs.workers = [
    fetcher("fetcher"),
    // Granted something it no longer declares: it can still be taken back.
    { ...fetcher("old"), declared: [], granted: ["catalog:read"] },
  ];
  await page.goto("/maintenance/requests");
  await expect(
    page.getByText("Nobody has asked this library for anything yet."),
  ).toBeVisible();

  const policy = page.getByRole("combobox", {
    name: "Albums and other releases",
  });
  await expect(policy).toHaveValue("off");
  await policy.selectOption("manual");
  await expect(policy).toHaveValue("manual");

  const grants = page.locator(".job-grants");
  const row = grants.getByRole("listitem").filter({ hasText: "fetcher" });
  const fetch = row.getByRole("checkbox", {
    name: "Fetch albums and other releases",
  });
  await expect(fetch).not.toBeChecked();
  // The box says what the server answered, so it moves once it has: a click
  // and a wait, where `check()` would want it ticked at once.
  await fetch.click();
  await expect(fetch).toBeChecked();
  const deliver = row.getByRole("checkbox", {
    name: "Deliver files to this library",
  });
  await deliver.click();
  await expect(deliver).toBeChecked();

  const old = grants.getByRole("listitem").filter({ hasText: "old" });
  await expect(old.getByText("not in force")).toBeVisible();
  await old
    .getByRole("checkbox", { name: "Read this library's catalogue" })
    .click();
  await expect(old.getByText("It has declared nothing")).toBeVisible();

  expect(jobs.writes).toEqual([
    'PUT /api/v2/libraries/library-1/job-policies {"policies":[{"kind":"acquire.release","policy":"manual"}]}',
    'PUT /api/v2/libraries/library-1/workers/worker-fetcher {"capabilities":["job:acquire.release"]}',
    'PUT /api/v2/libraries/library-1/workers/worker-fetcher {"capabilities":["job:acquire.release","library:deliver"]}',
    'PUT /api/v2/libraries/library-1/workers/worker-old {"capabilities":[]}',
  ]);
  await expectNoWcagViolations(page);
});

/**
 * A grant is written whole, and the screen may be older than the server:
 * what another manager took away since it was drawn is not handed back with
 * the one change made here.
 */
test("changes one capability without handing back what was taken away", async ({
  page,
}) => {
  const worker = {
    ...fetcher("fetcher"),
    granted: ["job:acquire.release", "library:deliver"],
    in_force: ["job:acquire.release", "library:deliver"],
  };
  jobs.workers = [worker];
  await page.goto("/maintenance/requests");
  const row = page
    .locator(".job-grants")
    .getByRole("listitem")
    .filter({ hasText: "fetcher" });
  const fetch = row.getByRole("checkbox", {
    name: "Fetch albums and other releases",
  });
  const deliver = row.getByRole("checkbox", {
    name: "Deliver files to this library",
  });
  await expect(fetch).toBeChecked();
  await expect(deliver).toBeChecked();

  // Taken back from another screen, since this one was drawn.
  worker.granted = ["job:acquire.release"];
  worker.in_force = ["job:acquire.release"];
  await fetch.click();
  await expect(fetch).not.toBeChecked();
  await expect(deliver).not.toBeChecked();
  expect(jobs.writes).toEqual([
    'PUT /api/v2/libraries/library-1/workers/worker-fetcher {"capabilities":[]}',
  ]);
});

/**
 * Approving names the edition. The list is MusicBrainz's for the record's
 * release group, found by the title and artist the request gave; choosing one
 * shows the tracks the worker will fetch, and the approval carries it.
 */
test("approves a request with the edition chosen", async ({ page }) => {
  jobs.list = [pendingJob("job-1", "Fixture Album")];
  await page.goto("/maintenance/requests");
  const row = page.getByRole("listitem").filter({ hasText: "Fixture Album" });
  await expect(row.getByText("Asked by mina")).toBeVisible();
  await expect(row.getByText("mina: For the road trip")).toBeVisible();
  await row.getByRole("button", { name: "Approve: Fixture Album" }).click();

  const dialog = page.getByRole("dialog", { name: "Edition of Fixture Album" });
  // The two editions of the record, and not the other record's.
  await expect(dialog.getByRole("radio")).toHaveCount(2);
  const approve = dialog.getByRole("button", {
    name: "Approve with this edition",
  });
  await expect(approve).toBeDisabled();
  expect(jobs.searches).toHaveLength(1);
  const asked = new URLSearchParams(jobs.searches[0]);
  expect(asked.get("q")).toBe("Fixture Album");
  expect(asked.get("artist")).toBe("Fixture Artist");
  expect(asked.get("release_group")).toBe(GROUP);

  await dialog.getByRole("radio", { name: /Deluxe/ }).check();
  await expect(
    dialog.getByText("3 tracks — Fixture Album (Deluxe)"),
  ).toBeVisible();
  await expect(dialog.getByText("Track 3")).toBeVisible();
  await expectNoWcagViolations(page);
  await approve.click();

  await expect(dialog).toBeHidden();
  expect(jobs.writes).toEqual([
    `POST /api/v2/libraries/library-1/jobs/job-1/approve {"release_mbid":"${DELUXE}"}`,
  ]);
  // No longer waiting for anybody: queued, and offered to be stopped.
  await expect(row.locator(".badge")).toHaveText("Queued");
  await expect(
    row.getByRole("button", { name: "Stop: Fixture Album" }),
  ).toBeVisible();
});

/**
 * An edition MusicBrainz did not list is pasted, by its address. One of
 * another record is said to be so before anything is sent, since the server
 * would refuse it.
 */
test("takes a pasted edition, and refuses one of another record", async ({
  page,
}) => {
  jobs.list = [pendingJob("job-1", "Fixture Album")];
  await page.goto("/maintenance/requests");
  await page.getByRole("button", { name: "Approve: Fixture Album" }).click();
  const dialog = page.getByRole("dialog", { name: "Edition of Fixture Album" });
  const paste = dialog.getByRole("textbox", { name: /Not listed\?/ });
  const approve = dialog.getByRole("button", {
    name: "Approve with this edition",
  });

  await paste.fill("Fixture Album deluxe");
  await expect(
    dialog.getByText("That is not a MusicBrainz release."),
  ).toBeVisible();
  await expect(approve).toBeDisabled();

  await paste.fill(`https://musicbrainz.org/release/${ELSEWHERE}`);
  await expect(dialog.getByRole("alert")).toHaveText(
    "This edition belongs to another record than the one that was asked for.",
  );
  await expect(approve).toBeDisabled();

  // One MusicBrainz does not know: an approval would be refused the same,
  // and asking again would change nothing.
  await paste.fill(`https://musicbrainz.org/release/${UNKNOWN}`);
  await expect(dialog.getByRole("alert")).toHaveText(
    "MusicBrainz knows no such release.",
  );
  await expect(approve).toBeDisabled();
  await expect(dialog.getByRole("button", { name: "Try again" })).toHaveCount(
    0,
  );

  await paste.fill(`https://musicbrainz.org/release/${STANDARD}/cover-art`);
  await expect(dialog.getByText("2 tracks — Fixture Album")).toBeVisible();
  await expect(approve).toBeEnabled();
  // Edited into something that is no release: nothing is chosen any more,
  // not the edition pasted a moment ago.
  await paste.fill(`https://musicbrainz.org/release/${STANDARD}x`);
  await expect(approve).toBeDisabled();
  await expect(dialog.getByText("2 tracks — Fixture Album")).toHaveCount(0);
  await paste.fill(`https://musicbrainz.org/release/${STANDARD}/cover-art`);
  await expect(approve).toBeEnabled();
  await approve.click();
  await expect(dialog).toBeHidden();
  expect(jobs.writes).toEqual([
    `POST /api/v2/libraries/library-1/jobs/job-1/approve {"release_mbid":"${STANDARD}"}`,
  ]);
});

/**
 * A job whose request named its edition is approved as it stands. Ending a
 * job asks twice; and a decision the server no longer takes, because the job
 * moved on meanwhile, says so and reads the list again.
 */
test("approves a named edition at once, and asks twice before ending a job", async ({
  page,
}) => {
  jobs.list = [
    { ...pendingJob("job-1", "Named Record"), release_mbid: STANDARD },
    pendingJob("job-2", "Unwanted Record"),
    {
      ...pendingJob("job-3", "Running Record"),
      state: "delivering",
      worker: { id: "worker-fetcher", name: "fetcher" },
      phase: "downloading",
      progress_bytes: 30,
      progress_total: 120,
      attempts: 2,
    },
  ];
  await page.goto("/maintenance/requests");

  const named = page.getByRole("listitem").filter({ hasText: "Named Record" });
  await expect(named.getByText("The request names its edition.")).toBeVisible();
  // An edition MusicBrainz does not know, or of another record: said as
  // such, since nothing but a refusal is left to do about it.
  jobs.refuseNext = 422;
  await named.getByRole("button", { name: "Approve: Named Record" }).click();
  await expect(page.locator(".jobs-review > .error")).toContainText(
    "The request can only be refused.",
  );
  await named.getByRole("button", { name: "Approve: Named Record" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(named.locator(".badge")).toHaveText("Queued");

  const unwanted = page
    .getByRole("listitem")
    .filter({ hasText: "Unwanted Record" });
  const refuse = unwanted.getByRole("button", {
    name: "Refuse: Unwanted Record",
  });
  await refuse.click();
  // Armed, and nothing sent yet; its name says what it now shows, and still
  // which decision about which record.
  await expect(refuse).toHaveText("Click again to confirm");
  await expect(refuse).toHaveAccessibleName(
    "Click again to confirm — Refuse: Unwanted Record",
  );
  expect(jobs.writes).toHaveLength(2);
  await refuse.click();
  await expect(unwanted.locator(".badge")).toHaveText("Refused");

  const running = page
    .getByRole("listitem")
    .filter({ hasText: "Running Record" });
  await expect(
    running.getByText("with fetcher · downloading · attempt 2"),
  ).toBeVisible();
  await expect(
    running.getByRole("progressbar", { name: "Progress of Running Record" }),
  ).toHaveAttribute("value", "30");
  // The job ended elsewhere meanwhile: the server refuses, and the list
  // read again says where it went.
  jobs.refuseNext = 409;
  jobs.movedTo = "succeeded";
  const stop = running.getByRole("button", { name: "Stop: Running Record" });
  await stop.click();
  await stop.click();
  await expect(page.locator(".jobs-review > .error")).toHaveText(
    "This request had already moved on. The list has been read again.",
  );
  await expect(running.locator(".badge")).toHaveText("Done");

  expect(jobs.writes).toEqual([
    "POST /api/v2/libraries/library-1/jobs/job-1/approve {}",
    "POST /api/v2/libraries/library-1/jobs/job-1/approve {}",
    "POST /api/v2/libraries/library-1/jobs/job-2/refuse",
    "POST /api/v2/libraries/library-1/jobs/job-3/cancel",
  ]);
});

/**
 * A publication that stopped says why, and is tried again or given up; it is
 * not offered to be stopped, since its files are already the library's. What
 * is over says how it ended and what it brought.
 */
test("retries and abandons a publication that stopped", async ({ page }) => {
  jobs.list = [
    {
      ...pendingJob("job-1", "Stopped Record"),
      state: "publishing",
      publication_blocked: "final_path_taken",
      publication_blocked_at: 1_700_000_200_000,
    },
    {
      ...pendingJob("job-2", "Lost Record"),
      state: "publishing",
      publication_blocked: "file_missing",
      publication_blocked_at: 1_700_000_200_000,
    },
    {
      ...pendingJob("job-3", "Partial Record"),
      state: "succeeded",
      delivery: {
        delivered: 1,
        total: 2,
        missing: [
          {
            track_mbid: "track-2",
            recording_mbid: "recording-2",
            disc: 1,
            position: 2,
            title: "The Missing One",
            length_ms: null,
          },
        ],
        files: [{ track_mbid: "track-1", track_id: "t1" }],
      },
    },
    {
      ...pendingJob("job-4", "Failed Record"),
      state: "failed",
      error_code: "rejected_content",
      error_detail: "wrong album <b>entirely</b>",
    },
  ];
  await page.goto("/maintenance/requests");

  const stopped = page
    .getByRole("listitem")
    .filter({ hasText: "Stopped Record" });
  await expect(stopped.locator(".badge")).toHaveText("Stopped");
  await expect(
    stopped.getByText("A different file already has the name"),
  ).toBeVisible();
  await expect(
    stopped.getByRole("button", { name: "Stop: Stopped Record" }),
  ).toHaveCount(0);
  await stopped
    .getByRole("button", { name: "Try again: Stopped Record" })
    .click();
  await expect(stopped.locator(".badge")).toHaveText("Publishing");

  const lost = page.getByRole("listitem").filter({ hasText: "Lost Record" });
  const abandon = lost.getByRole("button", { name: "Abandon: Lost Record" });
  await abandon.click();
  await abandon.click();
  await expect(lost.locator(".badge")).toHaveText("Failed");
  // With the reason it had stopped for, in words and not as its code.
  await expect(
    lost.getByText(
      "Its publication was abandoned. — One of its files is no longer there.",
    ),
  ).toBeVisible();

  const partial = page
    .getByRole("listitem")
    .filter({ hasText: "Partial Record" });
  await expect(partial.getByText("1 of 2 tracks delivered")).toBeVisible();
  await partial.getByText("1 track missing").click();
  await expect(partial.getByText("The Missing One")).toBeVisible();

  // A worker's own words are text, whatever they hold.
  const failed = page
    .getByRole("listitem")
    .filter({ hasText: "Failed Record" });
  await expect(
    failed.getByText(
      "What the worker found was not this record. — wrong album <b>entirely</b>",
    ),
  ).toBeVisible();

  expect(jobs.writes).toEqual([
    "POST /api/v2/libraries/library-1/jobs/job-1/publication/retry",
    "POST /api/v2/libraries/library-1/jobs/job-2/publication/abandon",
  ]);
  await expectNoWcagViolations(page);
});

/**
 * MusicBrainz cannot always be asked. The dialog says so in place of a list,
 * and asks again when told to, once it answers.
 */
test("says when MusicBrainz cannot be asked", async ({ page }) => {
  jobs.list = [pendingJob("job-1", "Fixture Album")];
  jobs.catalogueDown = true;
  await page.goto("/maintenance/requests");
  await page.getByRole("button", { name: "Approve: Fixture Album" }).click();
  const dialog = page.getByRole("dialog", { name: "Edition of Fixture Album" });
  await expect(dialog.getByRole("alert")).toHaveText(
    "MusicBrainz cannot be asked right now. Try again in a moment.",
  );
  await expect(
    dialog.getByRole("button", { name: "Approve with this edition" }),
  ).toBeDisabled();
  expect(jobs.writes).toEqual([]);

  jobs.catalogueDown = false;
  await dialog.getByRole("button", { name: "Try again" }).click();
  await expect(dialog.getByRole("radio")).toHaveCount(2);
  await expect(dialog.getByRole("alert")).toHaveCount(0);

  // An edition is not approved before it has been asked about: the button
  // waits for its tracks, or for MusicBrainz to be said unreachable. Then it
  // can be sent, since an approval waits far longer than a lookup, and the
  // tracks can be asked for again.
  const approve = dialog.getByRole("button", {
    name: "Approve with this edition",
  });
  let answer = () => {};
  jobs.lookupHeld = new Promise<void>((resolve) => {
    answer = resolve;
  });
  jobs.catalogueDown = true;
  await dialog.getByRole("radio", { name: /Deluxe/ }).check();
  await expect(approve).toBeDisabled();
  answer();
  await expect(dialog.getByRole("alert")).toHaveText(
    "MusicBrainz cannot be asked right now. Try again in a moment.",
  );
  await expect(approve).toBeEnabled();
  jobs.catalogueDown = false;
  jobs.lookupHeld = null;
  await dialog.getByRole("button", { name: "Try again" }).click();
  await expect(dialog.getByText("Track 3")).toBeVisible();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  await expect(approve).toBeEnabled();
  expect(jobs.writes).toEqual([]);
});

/**
 * A job refused from another screen is still listed here until the next
 * reading. Approving it is refused at once, and the reading that follows
 * takes the dialog away: the page is where the refusal is said.
 */
test("says on the page that the job an edition was chosen for had moved on", async ({
  page,
}) => {
  jobs.list = [pendingJob("job-1", "Fixture Album")];
  await page.goto("/maintenance/requests");
  await page.getByRole("button", { name: "Approve: Fixture Album" }).click();
  const dialog = page.getByRole("dialog", { name: "Edition of Fixture Album" });
  await dialog.getByRole("radio", { name: /Deluxe/ }).check();
  await expect(dialog.getByText("Track 3")).toBeVisible();

  jobs.refuseNext = 409;
  jobs.movedTo = "refused";
  await dialog
    .getByRole("button", { name: "Approve with this edition" })
    .click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator(".jobs-review").getByRole("alert")).toHaveText(
    "This request had already moved on. The list has been read again.",
  );
  await expect(
    page.getByRole("listitem").filter({ hasText: "Fixture Album" }),
  ).toContainText("Refused");
});

/**
 * An approval waits on MusicBrainz, and the job can be decided from another
 * screen meanwhile: the next reading takes the dialog away with the job it
 * was about. What the server then answers is still said, on the page.
 */
test("says what became of an approval whose dialog the list took away", async ({
  page,
}) => {
  const job = pendingJob("job-1", "Fixture Album");
  jobs.list = [job];
  await page.clock.install();
  await page.goto("/maintenance/requests");
  await page.getByRole("button", { name: "Approve: Fixture Album" }).click();
  const dialog = page.getByRole("dialog", { name: "Edition of Fixture Album" });
  await dialog.getByRole("radio", { name: /Deluxe/ }).check();
  await expect(dialog.getByText("Track 3")).toBeVisible();

  let answer = () => {};
  jobs.held = new Promise<void>((resolve) => {
    answer = resolve;
  });
  // Not the refusal of a job that moved on, which is the page's to say
  // wherever the dialog is: one the dialog would have said itself.
  jobs.refuseNext = 503;
  await dialog
    .getByRole("button", { name: "Approve with this edition" })
    .click();
  await expect.poll(() => jobs.writes).toHaveLength(1);
  // Refused from another screen while this approval waits.
  job.state = "refused";
  job.updated_at += 1;
  await page.clock.fastForward(ONE_REFRESH_MS);
  await expect(dialog).toHaveCount(0);
  // The review's own alerts: the player has one of its own to raise.
  const review = page.locator(".jobs-review");
  await expect(review.getByRole("alert")).toHaveCount(0);

  answer();
  await expect(review.getByRole("alert")).toHaveText(
    "That could not be done. The list has been read again.",
  );
});

/**
 * Requests are an owner's and a manager's. A listener's Maintenance menu does
 * not list them, and their address says whose they are without asking the
 * server for anything it would refuse.
 */
test("keeps requests from a listener", async ({ page }) => {
  await page.route("**/api/v2/web/auth/refresh", (route) =>
    route.fulfill({
      json: { ...session, user: { ...session.user, role: "user" } },
    }),
  );
  mock.libraries = [
    { ...library("library-1", "Ma musique"), role: "listener" },
  ];
  const asked: string[] = [];
  page.on("request", (request) => {
    const { pathname } = new URL(request.url());
    if (/\/(jobs|workers|job-policies)$/.test(pathname)) asked.push(pathname);
  });
  await page.goto("/maintenance/requests");
  await expect(
    page.getByText(
      "Only this library's owners and managers decide its requests.",
    ),
  ).toBeVisible();
  await expect(
    page
      .getByRole("navigation", { name: "Maintenance sections" })
      .getByRole("link", { name: "Requests" }),
  ).toHaveCount(0);
  expect(asked).toEqual([]);
});
