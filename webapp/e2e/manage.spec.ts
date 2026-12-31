// Manage: its own rail, who is given it, the way back, and its overview.

import { expect, type Page, test } from "@playwright/test";

import {
  chooseLightTheme,
  expectNoWcagViolations,
} from "./fixtures/accessibility";
import { resetAndMockApi } from "./fixtures/api";
import { serveAttention } from "./fixtures/attention";
import { library, missingTrack, session } from "./fixtures/catalogue";
import { serveDuplicates } from "./fixtures/duplicates";
import { artistMatch, enrichment, match } from "./fixtures/enrichment";
import { jobs, pendingJob } from "./fixtures/jobs";
import { silentWav } from "./fixtures/media";
import { onPhoneNavigation } from "./fixtures/navigation";
import { serveQuality } from "./fixtures/quality";
import { mock } from "./fixtures/state";

test.beforeEach(resetAndMockApi);

const MAINTENANCE = [
  "Needs attention",
  "Missing files",
  "Quality",
  "Duplicates",
  "Requests",
  "MusicBrainz",
];
const SERVER = ["Libraries", "Accounts", "Activity", "Updates", "Workers"];

/** Manage's own navigation: the rail, or a phone's row of the same places. */
const places = (page: Page) =>
  page.getByRole("navigation", { name: "Manage sections" });

/** Signs in as an account that does not administer the server. */
const asMember = (page: Page) =>
  page.route("**/api/v2/web/auth/refresh", (route) =>
    route.fulfill({
      json: { ...session, user: { ...session.user, role: "user" } },
    }),
  );

/** The music's way into Manage, wherever this viewport draws it. */
async function openManage(page: Page) {
  if (await onPhoneNavigation(page)) {
    await page
      .locator(".mobile-navigation")
      .getByRole("button", { name: "More" })
      .click();
    await page
      .getByRole("dialog")
      .getByRole("link", { name: "Manage" })
      .click();
  } else {
    await page
      .locator(".sidebar-footer")
      .getByRole("link", { name: "Manage" })
      .click();
  }
}

/** What a server that checks for updates, and is on the last one, answers. */
const UPDATES = {
  policy: "ask",
  decision: true,
  enabled: true,
  current: "2.6.0",
  channel: "stable",
  latest: null,
  update_available: false,
  checked_at: 1_700_000_000_000,
  failure: null,
};

/** A library with something waiting on every page of its upkeep. */
async function serveUpkeep(page: Page) {
  mock.libraries = [
    {
      ...library("library-1", "Ma musique"),
      accepts_uploads: true,
      last_scan_completed_at: 1_700_000_000_000 as never,
    },
  ];
  mock.missingTracks = [1, 2, 3].map((n) => missingTrack(n, `Lost ${n}`));
  await serveAttention(page);
  await serveQuality(page);
  await serveDuplicates(page);
  enrichment.albums = [
    match("one", "First Record"),
    match("two", "Second Record", { state: "pending", paired_tracks: 1 }),
  ];
  jobs.list = [pendingJob("job-1", "Vespertine")];
}

/**
 * What each account is given of Manage. The rule is the plan's: it shows an
 * account what it may do there and nothing else, and a listener sees a music
 * player with no server furniture in it.
 */
test("gives an administrator who owns the library every place", async ({
  page,
}) => {
  mock.libraries = [
    { ...library("library-1", "Ma musique"), accepts_uploads: true },
  ];
  await page.goto("/albums");
  await openManage(page);
  await expect(page).toHaveURL((url) => url.pathname === "/maintenance");
  await expect(
    page.getByRole("heading", { name: "Overview", exact: true }),
  ).toBeVisible();
  await expect(places(page).getByRole("link")).toHaveText([
    "Overview",
    "Upload",
    ...MAINTENANCE,
    ...SERVER,
  ]);
});

for (const role of ["owner", "manager"] as const) {
  test(`gives a library's ${role} its upkeep and nothing of the server`, async ({
    page,
  }) => {
    await asMember(page);
    mock.libraries = [{ ...library("library-1", "Ma musique"), role }];
    const asked: string[] = [];
    page.on("request", (request) => {
      const { pathname } = new URL(request.url());
      if (
        /\/(admin\/|transcode\/status|server\/update|now-playing)/.test(
          `${pathname}/`,
        )
      ) {
        asked.push(pathname);
      }
    });
    await page.goto("/maintenance");
    await expect(places(page).getByRole("link")).toHaveText([
      "Overview",
      ...MAINTENANCE,
    ]);
    await expect(
      page.getByRole("heading", { name: "Ma musique", exact: true }),
    ).toBeVisible();
    await expect(page.locator(".overview-server")).toHaveCount(0);
    // Nor is the server asked for what it would refuse.
    expect(asked).toEqual([]);
  });
}

test("gives a listener no Manage, and the quality through Explore", async ({
  page,
}) => {
  await asMember(page);
  mock.libraries = [
    { ...library("library-1", "Ma musique"), role: "listener" },
  ];
  await page.goto("/explore");
  const tile = page
    .locator(".explore-grid")
    .getByRole("link", { name: "Quality" });
  await expect(tile).toBeVisible();
  await expect(page.locator('a[href="/maintenance"]')).toHaveCount(0);
  await tile.click();
  await expect(
    page.getByRole("heading", { name: "Quality", exact: true }),
  ).toBeVisible();
  // The music's navigation stays beside it, and no row of places over it.
  await expect(places(page)).toHaveCount(0);
  await expect(
    page.getByRole("link", { name: "Back to the music" }),
  ).toHaveCount(0);
  if (!(await onPhoneNavigation(page))) {
    await expect(
      page.locator(".primary-navigation").getByRole("link", { name: "Albums" }),
    ).toBeVisible();
  }
});

/** The first visit to a new server: it is under Manage that a library is made. */
test("gives an administrator without a library the server's places", async ({
  page,
}) => {
  mock.libraries = [];
  await page.goto("/settings/admin");
  await expect(
    page.getByRole("heading", { name: "Libraries", exact: true }),
  ).toBeVisible();
  await expect(places(page).getByRole("link")).toHaveText([
    "Overview",
    ...SERVER,
  ]);
  await expect(
    page.getByRole("button", { name: "Register and scan" }),
  ).toBeVisible();
});

/**
 * Two addresses of Manage are under Settings', kept from before the move. On
 * them one entry is current, the place that is open, and Settings is not.
 */
test("marks one place as current, never Settings with it", async ({
  page,
}, testInfo) => {
  mock.libraries = [
    { ...library("library-1", "Ma musique"), accepts_uploads: true },
  ];
  for (const [path, name] of [
    ["/maintenance", "Overview"],
    ["/maintenance/missing", "Missing files"],
    ["/settings/upload", "Upload"],
    ["/settings/admin", "Libraries"],
    ["/settings/admin/workers", "Workers"],
  ]) {
    await page.goto(path);
    await expect(places(page).locator('a[aria-current="page"]')).toHaveText([
      name,
    ]);
    // Brought into view, however far along the row or down the rail it is.
    await expect(places(page).locator('a[aria-current="page"]')).toBeInViewport(
      { ratio: 1 },
    );
    if (testInfo.project.name === "desktop") {
      await expect(page.locator(".sidebar a[data-status='active']")).toHaveText(
        [name],
      );
    } else {
      await page
        .locator(".mobile-navigation")
        .getByRole("button", { name: "More" })
        .click();
      await expect(
        page.getByRole("dialog").locator("a[aria-current='page']"),
      ).toHaveText(["Manage"]);
    }
  }
});

/**
 * Going to Manage and back is a change of rail, not of application: what
 * plays goes on, on the same element, and the way back leads to the page of
 * music that was left, its search with it.
 */
test("keeps playing through Manage and returns to the page it left", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "the way back is the rail's");
  await page.addInitScript(() => {
    const played = new Set<HTMLMediaElement>();
    (window as unknown as { __played: Set<HTMLMediaElement> }).__played =
      played;
    const play = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () {
      played.add(this);
      return play.call(this);
    };
  });
  const audio = silentWav(60);
  await page.route("**/api/v2/tracks/*/stream-ticket", (route) =>
    route.fulfill({
      json: {
        url: "/api/v2/stream/ticket-e2e",
        expires_at: Date.now() + 60_000,
      },
    }),
  );
  await page.route("**/api/v2/stream/*", (route) =>
    route.fulfill({ body: audio, headers: { "content-type": "audio/wav" } }),
  );
  const heard = () =>
    page.evaluate(() => {
      const all = [
        ...(window as unknown as { __played: Set<HTMLMediaElement> }).__played,
      ];
      return {
        elements: all.length,
        playing: all.filter((element) => !element.paused).length,
        at: Math.max(0, ...all.map((element) => element.currentTime)),
      };
    });

  await page.goto("/albums/album-2");
  await page.getByRole("button", { name: "Play album" }).click();
  await expect.poll(async () => (await heard()).at).toBeGreaterThan(0);

  await openManage(page);
  await places(page).getByRole("link", { name: "Accounts" }).click();
  await expect(
    page.getByRole("heading", { name: "Accounts", exact: true }),
  ).toBeVisible();
  const before = await heard();
  expect(before).toMatchObject({ elements: 1, playing: 1 });
  await expect.poll(async () => (await heard()).at).toBeGreaterThan(before.at);

  // By way of Settings, which is not music either.
  await page
    .locator(".sidebar-footer")
    .getByRole("link", { name: "Settings" })
    .click();
  await openManage(page);
  await page.getByRole("link", { name: "Back to the music" }).click();
  await expect(page).toHaveURL((url) => url.pathname === "/albums/album-2");
  expect(await heard()).toMatchObject({ elements: 1, playing: 1 });
});

/** A genre is an address holding whatever its name does. */
test("returns to a genre whose name needs encoding", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "the way back is the rail's");
  const address = `/genres/${encodeURIComponent("50% R&B/$oul")}`;
  await page.goto(address);
  await expect(page.locator("main h2").first()).toBeVisible();
  const before = new URL(page.url()).pathname;
  await openManage(page);
  await expect(
    page.getByRole("heading", { name: "Overview", exact: true }),
  ).toBeVisible();
  await page.getByRole("link", { name: "Back to the music" }).click();
  await expect(page).toHaveURL((url) => url.pathname === before);
});

/** Every place of the longest rail is in view at a desktop's 1440×900. */
test("fits Manage's rail at a common desktop height", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "the rail is desktop-only");
  mock.libraries = [
    { ...library("library-1", "Ma musique"), accepts_uploads: true },
    // A second one, so that the picker over the rail takes its room.
    library("library-2", "Les enfants"),
  ];
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/maintenance");
  await expect(places(page).getByRole("link")).toHaveCount(13);
  await page.evaluate(() => document.fonts.ready);
  const measured = await page.locator(".rail-scroll").evaluate((box) => ({
    height: box.clientHeight,
    content: box.scrollHeight,
    smallest: Math.min(
      ...[...box.querySelectorAll("a")].map(
        (target) => target.getBoundingClientRect().height,
      ),
    ),
  }));
  expect(measured.content).toBeLessThanOrEqual(measured.height);
  expect(measured.smallest).toBeGreaterThanOrEqual(24);
});

/** The overview says how much waits on each page, and leads there. */
test("counts what waits on each page and leads to it", async ({ page }) => {
  await serveUpkeep(page);
  mock.updateStatus = UPDATES;
  await page.goto("/maintenance");
  const cards = page
    .getByRole("list", { name: "Maintenance" })
    .getByRole("link");
  await expect(cards).toHaveText([
    "2Needs attention",
    "3Missing files",
    "1QualityProbably from a lossy file",
    "1Duplicates",
    "1RequestsTo decide",
    "2MusicBrainzTo decide",
  ]);

  const server = page.locator(".overview-server");
  await expect(server.getByRole("link")).toHaveText([
    "Libraries1",
    "Accounts1",
    "Playing now0",
    "TranscodingAvailable",
    "Updates2.6.0",
    "Workers0",
  ]);
  await expect(page.locator(".overview-library")).toContainText(
    /owner · last scan Nov 1\d, 2023/,
  );
  await expectNoWcagViolations(page);

  await cards.filter({ hasText: "Missing files" }).click();
  await expect(page).toHaveURL(
    (url) => url.pathname === "/maintenance/missing",
  );
});

test("keeps the overview readable in the light", async ({ page }) => {
  await serveUpkeep(page);
  await chooseLightTheme(page);
  await page.goto("/maintenance");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "default");
  await expect(page.locator(".overview-card[aria-busy='true']")).toHaveCount(0);
  await expectNoWcagViolations(page);
});

/**
 * A count that could not be read is not a zero: on this page a zero says
 * there is nothing to do there.
 */
test("says a count could not be read instead of drawing none", async ({
  page,
}) => {
  await serveUpkeep(page);
  await page.route("**/api/v2/libraries/library-1/attention", (route) =>
    route.fulfill({ status: 503, body: "" }),
  );
  await page.goto("/maintenance");
  const card = page
    .getByRole("list", { name: "Maintenance" })
    .getByRole("link", { name: /Needs attention/ });
  await expect(card).toContainText("We could not load this view", {
    timeout: 15_000,
  });
  await expect(card.locator(".overview-count")).toHaveText("–");
});

/** A scan started from the overview is followed there, and moves its counts. */
test("scans the library from the overview and counts again", async ({
  page,
}) => {
  await serveUpkeep(page);
  await page.goto("/maintenance");
  const missing = page
    .getByRole("list", { name: "Maintenance" })
    .getByRole("link", { name: /Missing files/ });
  await expect(missing).toContainText("3");
  mock.missingTracks = [missingTrack(1, "Lost 1")];
  const panel = page.locator(".overview-library");
  await panel.getByRole("button", { name: "Scan now" }).click();
  await expect(panel.getByText("10 of 10 files")).toBeVisible();
  await expect(missing).toContainText("1");
});

/**
 * A scan outlasts a visit to the page that started it, and its date is told on
 * the overview, which asks for it again: the list of libraries the tab opened
 * with says "never scanned" for as long as the tab lives.
 */
test("keeps a scan in sight across the pages, then tells its date", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "one path, one rail");
  let finishScan = () => {};
  const finished = new Promise<void>((resolve) => {
    finishScan = resolve;
  });
  await page.route("**/api/v2/scans/scan-1/events", async (route) => {
    await finished;
    // The first stream was given up with the page it was read on.
    await route.fallback().catch(() => {});
  });
  await page.goto("/settings/admin");
  await page.getByRole("button", { name: "Scan now" }).first().click();
  const panel = page.locator(".scan-panel");
  // The stream has not answered: the scan runs, and Accounts is opened.
  await expect(panel).toBeVisible();
  await expect(panel.getByText("Finished")).toHaveCount(0);
  await places(page).getByRole("link", { name: "Accounts" }).click();
  await expect(page.getByRole("heading", { name: "Accounts" })).toBeVisible();
  await expect(panel).toHaveCount(0);
  await places(page).getByRole("link", { name: "Libraries" }).click();
  await expect(panel).toBeVisible();

  finishScan();
  await expect(panel.getByText("Finished")).toBeVisible();
  mock.libraries = mock.libraries.map((held) => ({
    ...held,
    last_scan_completed_at: 1_700_000_000_000 as never,
  }));
  await places(page).getByRole("link", { name: "Overview" }).click();
  const overview = page.locator(".overview-library");
  await expect(overview).toContainText(/owner · last scan Nov 1\d, 2023/);
  // Over, and its page left: nobody comes back to it.
  await expect(overview.getByText("Finished")).toHaveCount(0);
});

/**
 * How a scan ended is told once: to somebody who was elsewhere when it did,
 * and not again. Nor does one that cannot be read any more, its library
 * deleted, bring its error back at every visit.
 */
for (const [how, status, told] of [
  ["ended", 200, "Finished"],
  ["was deleted", 404, "The progress stream could"],
] as const) {
  test(`tells once of a scan that ${how} while another page was open`, async ({
    page,
  }, testInfo) => {
    test.skip(testInfo.project.name !== "desktop", "one path, one rail");
    let away = false;
    await page.route("**/api/v2/scans/scan-1/events", async (route) => {
      // Running for as long as the page that started it is open.
      if (!away) return;
      if (status === 404) await route.fulfill({ status, json: {} });
      else await route.fallback();
    });
    await page.goto("/settings/admin");
    await page.getByRole("button", { name: "Scan now" }).first().click();
    const panel = page.locator(".scan-panel");
    await expect(panel).toBeVisible();
    const accounts = places(page).getByRole("link", { name: "Accounts" });
    const libraries = places(page).getByRole("link", { name: "Libraries" });
    await accounts.click();
    await expect(page.getByRole("heading", { name: "Accounts" })).toBeVisible();
    away = true;
    await libraries.click();
    await expect(panel).toContainText(told);
    await accounts.click();
    await expect(page.getByRole("heading", { name: "Accounts" })).toBeVisible();
    await libraries.click();
    await expect(
      page.getByRole("button", { name: "Scan now" }).first(),
    ).toBeVisible();
    await expect(panel).toHaveCount(0);
  });
}

/** A server that cannot answer for a moment says nothing about the scan. */
test("asks again for a scan the server could not tell of", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "one path, one rail");
  mock.scanFails = true;
  await page.goto("/settings/admin");
  await page.getByRole("button", { name: "Scan now" }).first().click();
  const panel = page.locator(".scan-panel");
  await expect(panel).toContainText("The progress stream could");
  await places(page).getByRole("link", { name: "Accounts" }).click();
  await expect(page.getByRole("heading", { name: "Accounts" })).toBeVisible();
  mock.scanFails = false;
  await places(page).getByRole("link", { name: "Libraries" }).click();
  await expect(panel).toContainText("Finished");
});

/** Artists wait for a decision as albums do, and none is applied without. */
test("counts the artists to decide with the albums", async ({ page }) => {
  await serveUpkeep(page);
  enrichment.albums = [];
  enrichment.artists = [
    artistMatch("artist-9", "Nine"),
    artistMatch("artist-10", "Ten"),
  ];
  await page.goto("/maintenance");
  await expect(
    page
      .getByRole("list", { name: "Maintenance" })
      .getByRole("link", { name: /MusicBrainz/ }),
  ).toHaveText("2MusicBrainzTo decide");
});

/**
 * The rail waits for the libraries: drawn before them, an administrator's
 * holds the server's places alone, and jumps when the others come.
 */
test("draws Manage's rail once, whole", async ({ page }, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "the rail is the desktop's");
  let answer = () => {};
  const answered = new Promise<void>((resolve) => {
    answer = resolve;
  });
  await page.route("**/api/v2/libraries", async (route) => {
    await answered;
    await route.fallback();
  });
  await page.goto("/maintenance");
  await expect(page.locator(".sidebar .brand")).toBeVisible();
  await expect(page.locator(".sidebar nav")).toHaveCount(0);
  answer();
  await expect(places(page).getByRole("link")).toHaveCount(12);
});

/** Uploads kept their address under Settings', and are no section of it. */
test("does not mark Settings open on the uploads of a listener", async ({
  page,
}, testInfo) => {
  test.skip(testInfo.project.name !== "desktop", "the rail is the desktop's");
  await asMember(page);
  mock.libraries = [
    { ...library("library-1", "Ma musique"), role: "listener" },
  ];
  await page.goto("/settings/upload");
  const settings = page
    .locator(".sidebar-footer")
    .getByRole("link", { name: "Settings" });
  await expect(settings).toBeVisible();
  await expect(page).toHaveURL((url) => url.pathname === "/settings/upload");
  await expect(settings).not.toHaveAttribute("aria-current", "page");
});

/** An administrator who only listens here cannot scan: the server refuses it. */
test("offers no scan to an account that may not start one", async ({
  page,
}) => {
  mock.libraries = [
    { ...library("library-1", "Ma musique"), role: "listener" },
  ];
  await page.goto("/maintenance");
  await expect(page.locator(".overview-library")).toContainText(
    "listener · never scanned",
  );
  await expect(page.getByRole("button", { name: "Scan now" })).toHaveCount(0);
  await expect(
    page.getByRole("list", { name: "Maintenance" }).getByRole("link"),
  ).toHaveCount(2);
});

/** The server's pages, in both themes; the others are with their own. */
for (const [path, heading] of [
  ["/settings/admin", "Libraries"],
  ["/settings/admin/accounts", "Accounts"],
  ["/settings/admin/activity", "Activity"],
  ["/settings/admin/updates", "Updates"],
  ["/settings/admin/workers", "Workers"],
  ["/settings/upload", "Upload to Ma musique"],
]) {
  for (const theme of ["light", "dark"]) {
    test(`keeps ${heading} readable in the ${theme}`, async ({ page }) => {
      mock.updateStatus = UPDATES;
      mock.libraries = [
        { ...library("library-1", "Ma musique"), accepts_uploads: true },
      ];
      if (theme === "light") await chooseLightTheme(page);
      await page.goto(path);
      if (theme === "dark") {
        await expect(page.locator("html")).toHaveClass(/dark/);
      } else {
        await expect(page.locator("html")).not.toHaveClass(/dark/);
      }
      await expect(
        page.getByRole("heading", { name: heading, exact: true }),
      ).toBeVisible();
      await expectNoWcagViolations(page);
      const overflow = await page.evaluate(
        () =>
          document.documentElement.scrollWidth -
          document.documentElement.clientWidth,
      );
      expect(overflow).toBeLessThanOrEqual(1);
    });
  }
}

/**
 * On a phone the form is a column, where a field's basis is its height: the
 * password's field was as tall as the screen.
 */
test("draws the Subsonic password's field one line tall", async ({ page }) => {
  await page.goto("/settings/admin/accounts");
  const field = page.getByPlaceholder("Dedicated Subsonic password");
  await expect(field).toBeVisible();
  const box = await field.boundingBox();
  expect(box?.height).toBeLessThan(64);
});
