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

/** What a dialog says of an approval answered 409. */
const CONFLICT =
  "This edition could not be approved: the request changed meanwhile, or another request already names this edition.";

/** What the page says of a job that was no longer to decide. */
const MOVED_ON = "This request had already moved on.";

/** What the page says of a page of older requests that was not read. */
const OLDER_FAILED = "Older requests could not be read.";

/** What the page says when its lists may be cut short. */
const CUT =
  "The lists below may be missing older requests. They are under “Older requests”, below the lists.";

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
    'PUT /api/v2/libraries/library-1/workers/worker-fetcher {"capabilities":["job:acquire.release"],"expected":[]}',
    'PUT /api/v2/libraries/library-1/workers/worker-fetcher {"capabilities":["job:acquire.release","library:deliver"],"expected":["job:acquire.release"]}',
    'PUT /api/v2/libraries/library-1/workers/worker-old {"capabilities":[],"expected":["catalog:read"]}',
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
    'PUT /api/v2/libraries/library-1/workers/worker-fetcher {"capabilities":[],"expected":["job:acquire.release"]}',
  ]);
});

/**
 * Between the reading a change is made on and its write, another manager can
 * still move the grant. The write says what was read, the server refuses one
 * built on a grant that is no longer, and the one change is made again on
 * the grant as it stands: what the other took away stays taken away.
 */
test("makes its one change again on a grant that moved under it", async ({
  page,
}) => {
  const both = ["job:acquire.release", "library:deliver"];
  const worker = { ...fetcher("fetcher"), granted: both, in_force: both };
  jobs.workers = [worker];
  await page.goto("/maintenance/requests");
  const grants = page.locator(".job-grants");
  const row = grants.getByRole("listitem").filter({ hasText: "fetcher" });
  const fetch = row.getByRole("checkbox", {
    name: "Fetch albums and other releases",
  });
  const deliver = row.getByRole("checkbox", {
    name: "Deliver files to this library",
  });
  await expect(fetch).toBeChecked();
  await expect(deliver).toBeChecked();

  // Another manager takes the delivery away once, right after the reading.
  jobs.afterWorkersRead = () => {
    jobs.afterWorkersRead = null;
    worker.granted = ["job:acquire.release"];
    worker.in_force = ["job:acquire.release"];
  };
  await fetch.click();
  await expect(fetch).not.toBeChecked();
  await expect(deliver).not.toBeChecked();
  expect(jobs.writes).toEqual([
    'PUT /api/v2/libraries/library-1/workers/worker-fetcher {"capabilities":["library:deliver"],"expected":["job:acquire.release","library:deliver"]}',
    'PUT /api/v2/libraries/library-1/workers/worker-fetcher {"capabilities":[],"expected":["job:acquire.release"]}',
  ]);
  await expect(grants.getByRole("alert")).toHaveCount(0);

  // A grant that moves under every reading: the change is given up after
  // three tries, said, and nothing was written.
  jobs.writes.length = 0;
  let turn = 0;
  jobs.afterWorkersRead = () => {
    turn += 1;
    worker.granted = turn % 2 ? both : [];
    worker.in_force = worker.granted;
  };
  await deliver.click();
  await expect(grants.getByRole("alert")).toHaveText(
    "The grant could not be saved.",
  );
  expect(jobs.writes).toHaveLength(3);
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
    "This request had already moved on.",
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
 * A 409 says the approval could not be made, not which job stood in its way.
 * While the job is still to decide the dialog stays and says it, for another
 * edition to be chosen. Once the list read again no longer has the job to
 * decide, as when it was refused from another screen, the dialog goes with
 * it and the page is where the refusal is said.
 */
test("keeps the dialog of a job still to decide, and says on the page that one moved on", async ({
  page,
}) => {
  jobs.list = [pendingJob("job-1", "Fixture Album")];
  await page.goto("/maintenance/requests");
  await page.getByRole("button", { name: "Approve: Fixture Album" }).click();
  const dialog = page.getByRole("dialog", { name: "Edition of Fixture Album" });
  const approve = dialog.getByRole("button", {
    name: "Approve with this edition",
  });
  // The dialog is drawn inside the review, so its alert counts there too.
  const alerts = page.locator(".jobs-review").getByRole("alert");
  await dialog.getByRole("radio", { name: /Deluxe/ }).check();
  await expect(dialog.getByText("Track 3")).toBeVisible();

  jobs.refuseNext = 409;
  await approve.click();
  await expect(dialog.getByRole("alert")).toHaveText(CONFLICT);
  await expect(approve).toBeEnabled();
  await expect(alerts).toHaveCount(1);

  jobs.refuseNext = 409;
  jobs.movedTo = "refused";
  await approve.click();
  await expect(dialog).toHaveCount(0);
  await expect(alerts).toHaveText(MOVED_ON);
  await expect(
    page.getByRole("listitem").filter({ hasText: "Fixture Album" }),
  ).toContainText("Refused");
});

/**
 * What the page says for a dialog the list took away is what the dialog was
 * still saying. A conflict left behind by choosing another edition is not
 * said again when the job is later decided from another screen.
 */
test("does not say on the page a conflict the dialog had stopped saying", async ({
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
  jobs.refuseNext = 409;
  await dialog
    .getByRole("button", { name: "Approve with this edition" })
    .click();
  await expect(dialog.getByRole("alert")).toHaveText(CONFLICT);

  await dialog.getByRole("radio").first().check();
  await expect(dialog.getByRole("alert")).toHaveCount(0);
  // Refused from another screen, with nothing asked from this one.
  job.state = "refused";
  job.updated_at += 1;
  await page.clock.fastForward(ONE_REFRESH_MS);
  await expect(dialog).toHaveCount(0);
  await expect(
    page.getByRole("listitem").filter({ hasText: "Fixture Album" }),
  ).toContainText("Refused");
  await expect(page.locator(".jobs-review").getByRole("alert")).toHaveCount(0);
});

/**
 * A job that is gone, or no longer this account's to decide, is answered 404:
 * there is nothing left to choose an edition for, whatever the list shown
 * still says, so the dialog closes and the page says it.
 */
test("closes the dialog of a job that is gone", async ({ page }) => {
  jobs.list = [pendingJob("job-1", "Fixture Album")];
  await page.goto("/maintenance/requests");
  await page.getByRole("button", { name: "Approve: Fixture Album" }).click();
  const dialog = page.getByRole("dialog", { name: "Edition of Fixture Album" });
  await dialog.getByRole("radio", { name: /Deluxe/ }).check();
  await expect(dialog.getByText("Track 3")).toBeVisible();

  jobs.refuseNext = 404;
  await dialog
    .getByRole("button", { name: "Approve with this edition" })
    .click();
  await expect(dialog).toHaveCount(0);
  await expect(page.locator(".jobs-review").getByRole("alert")).toHaveText(
    MOVED_ON,
  );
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
  // Not a conflict, which reaches the page another way once the dialog is
  // gone: a refusal only the dialog would have said.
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
  await expect(review.getByRole("alert")).toHaveText("That could not be done.");
});

/**
 * The requests to decide and the publications under way are each read apart
 * from the list, a hundred at a time, so that none is left behind newer
 * jobs. With more than a hundred in one of those states the oldest are in
 * that reading no longer: the page says some may be missing and where they
 * are, and stops saying it once the list has been read to its end.
 */
test("says when the lists may be missing older requests", async ({ page }) => {
  const waiting = Array.from({ length: 100 }, (_, at) =>
    pendingJob(`waiting-${at}`, `Record ${at}`),
  );
  // A hundred to decide and one that is over: the list has a second page,
  // and every request to decide is read.
  jobs.list = [...waiting, { ...pendingJob("over", "Over"), state: "refused" }];
  const read = page.waitForResponse((answer) =>
    answer.url().includes("state=pending"),
  );
  await page.goto("/maintenance/requests");
  await read;
  const review = page.locator(".jobs-review");
  const toDecide = review.locator(".jobs-decide .jobs-count");
  const older = review.getByRole("button", { name: "Older requests" });
  await expect(toDecide).toHaveText("100");
  await expect(older).toBeVisible();
  await expect(review.getByText(CUT)).toHaveCount(0);

  jobs.list = [...waiting, pendingJob("oldest", "Oldest")];
  await page.reload();
  await expect(toDecide).toHaveText("100");
  await expect(review.getByText(CUT)).toBeVisible();
  await older.click();
  await expect(toDecide).toHaveText("101");
  await expect(review.getByText(CUT)).toHaveCount(0);

  // The publications are read the same way.
  jobs.list = Array.from({ length: 101 }, (_, at) => ({
    ...pendingJob(`publishing-${at}`, `Record ${at}`),
    state: "publishing",
  }));
  await page.reload();
  await expect(review.getByText(CUT)).toBeVisible();
});

/**
 * The list stays on screen once it has been read, so a page of older
 * requests that could not be read leaves it as it was. The page says that
 * page was not read, for as long as it is not, and the button asks again.
 */
test("says when older requests could not be read", async ({ page }) => {
  jobs.list = [
    ...Array.from({ length: 100 }, (_, at) =>
      pendingJob(`waiting-${at}`, `Record ${at}`),
    ),
    { ...pendingJob("over", "Over"), state: "refused" },
  ];
  let down = true;
  await page.route(/\/jobs\?.*cursor=/, (route) =>
    down ? route.fulfill({ status: 500, json: {} }) : route.fallback(),
  );
  await page.clock.install();
  await page.goto("/maintenance/requests");
  const review = page.locator(".jobs-review");
  const older = review.getByRole("button", { name: "Older requests" });
  await expect(review.locator(".jobs-decide .jobs-count")).toHaveText("100");
  await expect(review.getByRole("alert")).toHaveCount(0);
  await older.click();
  await expect(review.getByRole("alert")).toHaveText(OLDER_FAILED);

  // The list read again on its own does not read that page, and does not
  // take back what was said of it. A request refused meanwhile is how the
  // test knows that reading has been shown.
  jobs.list[0].state = "refused";
  jobs.list[0].updated_at += 1;
  await page.clock.fastForward(ONE_REFRESH_MS);
  await expect(review.locator(".jobs-decide .jobs-count")).toHaveText("99");
  await expect(review.getByRole("alert")).toHaveText(OLDER_FAILED);

  down = false;
  await older.click();
  await expect(review.locator(".jobs-done .jobs-count")).toHaveText("2");
  await expect(review.getByRole("alert")).toHaveCount(0);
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
