// Podcast downloads for every account (RFC-035): what an episode offers, the
// account's share, and what each refusal says.

import { expect, type Page, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import {
  type Episode,
  episode,
  resetAndMockSmartAndPodcastApi,
  state,
} from "./fixtures/smart-playlists-and-podcasts";

test.beforeEach(resetAndMockSmartAndPodcastApi);

/** A show with these episodes, followed from the directory or by its feed. */
const follow = (episodes: Episode[], fromDirectory: boolean) => {
  state.channels = [
    {
      id: "channel-1",
      url: null,
      title: "Night Shift",
      description: null,
      site_url: null,
      image_url: null,
      artwork_hash: null,
      status: "completed",
      error: null,
      created_at: 1,
      refreshed_at: 1,
      episode_count: episodes.length,
      from_directory: fromDirectory,
      episodes,
    },
  ];
};

const row = (page: Page, title: string) =>
  page.locator(".podcast-episodes li").filter({ hasText: title });

test("lets a listener download an episode of a directory's show, and give it back", async ({
  page,
}) => {
  state.canManage = false;
  state.listenerDownloads = true;
  follow([episode("episode-1", "First night")], true);
  await page.goto("/podcasts?channel=channel-1");

  const first = row(page, "First night");
  await expect(first).toContainText("not downloaded");
  // Its share, before anything is asked: nothing of two gigabytes.
  await expect(page.locator(".podcast-share")).toHaveText(
    "Your downloads use 0 kB of 2 GB.",
  );
  // Nothing an administrator alone may do is offered beside it.
  await expect(first.getByRole("button", { name: "Delete" })).toHaveCount(0);
  await expect(
    first.getByRole("button", { name: "Remove the download" }),
  ).toHaveCount(0);

  await first.getByRole("button", { name: "Download", exact: true }).click();
  await expect.poll(() => state.podcastWrites).toEqual(["download episode-1"]);
  await expect(first).toContainText("ready");
  await expect(
    first.getByRole("button", { name: "Play First night" }),
  ).toBeVisible();
  // The share is read again with the episode: the copy is counted.
  await expect(page.locator(".podcast-share")).toHaveText(
    "Your downloads use 7.9 kB of 2 GB.",
  );
  await expect(first.getByRole("button", { name: "Delete" })).toHaveCount(0);
  await expectNoWcagViolations(page);

  await first.getByRole("button", { name: "Remove the download" }).click();
  await expect
    .poll(() => state.podcastWrites)
    .toEqual(["download episode-1", "give back episode-1"]);
  // Back in the list, to be asked for again, and off the share.
  await expect(first).toContainText("not downloaded");
  await expect(
    first.getByRole("button", { name: "Download", exact: true }),
  ).toBeVisible();
  await expect(page.locator(".podcast-share")).toHaveText(
    "Your downloads use 0 kB of 2 GB.",
  );
});

test("offers a listener no download from a show added by its feed, nor another account's copy to remove", async ({
  page,
}) => {
  state.canManage = false;
  state.listenerDownloads = true;
  follow(
    [
      episode("episode-1", "First night"),
      episode("episode-2", "Second night", {
        status: "completed",
        suffix: "wav",
        size: 8044,
      }),
    ],
    false,
  );
  await page.goto("/podcasts?channel=channel-1");

  await expect(row(page, "First night")).toContainText("not downloaded");
  await expect(
    row(page, "First night").getByRole("button", {
      name: "Download",
      exact: true,
    }),
  ).toHaveCount(0);
  // Stored for somebody else: played by everyone, given back by its asker.
  const second = row(page, "Second night");
  await expect(
    second.getByRole("button", { name: "Play Second night" }),
  ).toBeVisible();
  await expect(
    second.getByRole("button", { name: "Remove the download" }),
  ).toHaveCount(0);
});

for (const [code, status, sentence] of [
  [
    "podcast_download_share_full",
    409,
    "Your downloads take as much room as one account may. Remove one to make room.",
  ],
  [
    "podcast_downloads_share_full",
    409,
    "There is no room left for downloads on this server. It comes back when a download is removed.",
  ],
  [
    "podcast_downloads_busy",
    429,
    "Too many episodes are waiting to be downloaded. Try again in a moment.",
  ],
  [
    "podcast_downloads_hour_spent",
    429,
    "You have asked for as many downloads as one hour allows. Try again later.",
  ],
] as const) {
  test(`says why a download was refused with ${code}`, async ({ page }) => {
    state.canManage = false;
    state.listenerDownloads = true;
    state.downloadRefusal = { status, code };
    follow([episode("episode-1", "First night")], true);
    await page.goto("/podcasts?channel=channel-1");

    const first = row(page, "First night");
    await first.getByRole("button", { name: "Download", exact: true }).click();
    await expect(page.getByRole("alert")).toHaveText(sentence);
    await expect(first).toContainText("not downloaded");
  });
}

test("gives an administrator the removal beside the deletion, and reads a share that stopped a download", async ({
  page,
}) => {
  follow(
    [
      episode("episode-1", "First night", {
        status: "completed",
        suffix: "wav",
        size: 8044,
      }),
      episode("episode-2", "Second night", {
        status: "error",
        error: "share_exceeded",
      }),
      episode("episode-3", "Third night", {
        status: "error",
        error: "http_404",
      }),
    ],
    false,
  );
  await page.goto("/podcasts?channel=channel-1");

  // No share holds an administrator: none is shown.
  await expect(row(page, "First night")).toContainText("ready");
  await expect(page.locator(".podcast-share")).toHaveCount(0);
  const first = row(page, "First night");
  await expect(first.getByRole("button", { name: "Delete" })).toBeVisible();
  await expect(row(page, "Second night")).toContainText(
    "download failed (it did not fit in the room left for downloads)",
  );
  // A word with no sentence of its own is shown as it is.
  await expect(row(page, "Third night")).toContainText(
    "download failed (http_404)",
  );

  await first.getByRole("button", { name: "Remove the download" }).click();
  await expect.poll(() => state.podcastWrites).toEqual(["give back episode-1"]);
  await expect(first).toContainText("not downloaded");
  await expect(
    first.getByRole("button", { name: "Download", exact: true }),
  ).toBeVisible();
});

test("shows an episode ready, and the share it takes, once its download ends", async ({
  page,
}) => {
  state.canManage = false;
  state.listenerDownloads = true;
  const waiting = episode("episode-1", "First night", {
    status: "downloading",
    requested_by_me: true,
  });
  follow([waiting], true);
  await page.goto("/podcasts?channel=channel-1");

  const first = row(page, "First night");
  await expect(first).toContainText("waiting to download");
  await expect(page.locator(".podcast-share")).toHaveText(
    "Your downloads use 0 kB of 2 GB.",
  );
  // Nothing to play or ask for yet; the asker may give it up.
  await expect(
    first.getByRole("button", { name: "Download", exact: true }),
  ).toHaveCount(0);
  await expect(
    first.getByRole("button", { name: "Remove the download" }),
  ).toBeVisible();

  // The server finishes it. Nobody touches the page: it reads again.
  Object.assign(waiting, { status: "completed", suffix: "wav", size: 8044 });
  await expect(
    first.getByRole("button", { name: "Play First night" }),
  ).toBeVisible({ timeout: 15_000 });
  await expect(page.locator(".podcast-share")).toHaveText(
    "Your downloads use 7.9 kB of 2 GB.",
  );
});

test("counts a download that ended before the share was read again", async ({
  page,
}) => {
  state.canManage = false;
  state.listenerDownloads = true;
  follow([episode("episode-1", "First night")], true);
  await page.goto("/podcasts?channel=channel-1");
  const first = row(page, "First night");
  await expect(page.locator(".podcast-share")).toHaveText(
    "Your downloads use 0 kB of 2 GB.",
  );

  // Every read the page made on arriving has been answered: the one that
  // is answered late is the one the request below sets off.
  await page.waitForLoadState("networkidle");
  // The share is read while the download runs, the episodes once it ended.
  state.staleShareOnce = true;
  await first.getByRole("button", { name: "Download", exact: true }).click();
  await expect(
    first.getByRole("button", { name: "Play First night" }),
  ).toBeVisible();
  await expect(page.locator(".podcast-share")).toHaveText(
    "Your downloads use 7.9 kB of 2 GB.",
  );
});

test("still shows an episode ready when the read after its request failed", async ({
  page,
}) => {
  follow([episode("episode-1", "First night")], false);
  await page.goto("/podcasts?channel=channel-1");
  const first = row(page, "First night");
  await expect(first).toContainText("not downloaded");

  // Accepted, and the read that follows fails: the episodes the page holds
  // say nothing of a download. It looks again all the same.
  state.failChannelReadOnce = true;
  await first.getByRole("button", { name: "Download", exact: true }).click();
  await expect.poll(() => state.failChannelReadOnce).toBe(false);
  await expect(
    first.getByRole("button", { name: "Play First night" }),
  ).toBeVisible({ timeout: 15_000 });
});

test("still shows an episode ready when its show was hidden and opened again after a failed read", async ({
  page,
}) => {
  // Narrow enough for the episodes to open under the list, and to be hidden.
  await page.setViewportSize({ width: 800, height: 900 });
  follow([episode("episode-1", "First night")], false);
  await page.goto("/podcasts?channel=channel-1");
  const first = row(page, "First night");
  await expect(first).toContainText("not downloaded");

  state.failChannelReadOnce = true;
  await first.getByRole("button", { name: "Download", exact: true }).click();
  await expect.poll(() => state.failChannelReadOnce).toBe(false);
  // The panel goes, and with it whatever it remembered of the request.
  await page.getByRole("button", { name: "Hide" }).click();
  await expect(page.locator("#podcast-panel")).toHaveCount(0);
  await page.getByRole("button", { name: "Episodes" }).click();
  await expect(
    row(page, "First night").getByRole("button", { name: "Play First night" }),
  ).toBeVisible({ timeout: 15_000 });
});

test("shows a listener its share, and its copy to give back, when downloads are closed", async ({
  page,
}) => {
  state.canManage = false;
  follow(
    [
      episode("episode-1", "First night", {
        status: "completed",
        suffix: "wav",
        size: 8044,
        requested_by_me: true,
      }),
      episode("episode-2", "Second night"),
    ],
    true,
  );
  await page.goto("/podcasts?channel=channel-1");

  // No share to speak of while downloads are closed: what its copy takes.
  await expect(page.locator(".podcast-share")).toHaveText(
    "Your downloads use 7.9 kB.",
  );
  await expect(
    row(page, "First night").getByRole("button", {
      name: "Remove the download",
    }),
  ).toBeVisible();
  // Given back, it holds nothing, and nothing is said of a share.
  await row(page, "First night")
    .getByRole("button", { name: "Remove the download" })
    .click();
  await expect(row(page, "First night")).toContainText("not downloaded");
  await expect(page.locator(".podcast-share")).toHaveCount(0);
  await expect(
    row(page, "Second night").getByRole("button", {
      name: "Download",
      exact: true,
    }),
  ).toHaveCount(0);
});

test("sends one removal for a button pressed twice", async ({ page }) => {
  follow(
    [
      episode("episode-1", "First night", {
        status: "completed",
        suffix: "wav",
        size: 8044,
      }),
    ],
    false,
  );
  await page.goto("/podcasts?channel=channel-1");
  const first = row(page, "First night");
  await first.getByRole("button", { name: "Remove the download" }).dblclick();
  await expect(first).toContainText("not downloaded");
  await expect(
    first.getByRole("button", { name: "Download", exact: true }),
  ).toBeEnabled();
  expect(state.podcastWrites).toEqual(["give back episode-1"]);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("shows how far a download has got, and follows it", async ({ page }) => {
  const running = episode("episode-1", "First night", {
    status: "downloading",
    downloaded_bytes: 512 * 1024,
    download_total_bytes: 2048 * 1024,
  });
  follow(
    [
      running,
      // Accepted, and behind the first: nothing has arrived of it.
      episode("episode-2", "Second night", { status: "downloading" }),
      // From a host that did not say how long its answer is.
      episode("episode-3", "Third night", {
        status: "downloading",
        downloaded_bytes: 3 * 1024 * 1024,
      }),
    ],
    false,
  );
  await page.goto("/podcasts?channel=channel-1");

  const first = row(page, "First night");
  await expect(first).toContainText("downloading · 25%");
  await expect(first.locator("progress")).toHaveJSProperty("value", 0.25);
  await expect(row(page, "Second night")).toContainText("waiting to download");
  const third = row(page, "Third night");
  await expect(third).toContainText("downloading · 3 MB");
  // No share to show: the bar runs without one.
  await expect(third.locator("progress")).toHaveJSProperty("position", -1);
  await expectNoWcagViolations(page);

  // More arrives. Nobody touches the page: it reads again.
  running.downloaded_bytes = 1536 * 1024;
  await expect(first).toContainText("downloading · 75%", { timeout: 15_000 });
  await expect(first.locator("progress")).toHaveJSProperty("value", 0.75);

  Object.assign(running, {
    status: "completed",
    suffix: "wav",
    size: 2048 * 1024,
    downloaded_bytes: undefined,
    download_total_bytes: undefined,
  });
  await expect(
    first.getByRole("button", { name: "Play First night" }),
  ).toBeVisible({ timeout: 15_000 });
  await expect(first.locator("progress")).toHaveCount(0);
});

test("keeps an administrator's two removals in one cell of the row", async ({
  page,
}) => {
  follow(
    [
      episode("episode-1", "First night", {
        status: "completed",
        suffix: "wav",
        size: 8044,
      }),
    ],
    false,
  );
  await page.goto("/podcasts?channel=channel-1");
  const first = row(page, "First night");
  await expect(first.getByRole("button", { name: "Delete" })).toBeVisible();
  // Read in one pass: the page settles into place as it arrives, and three
  // boxes read one after the other are three moments of it.
  const [play, remove, gone] = await first.evaluate((item) =>
    Array.from(item.querySelectorAll("button"), (button) => {
      const box = button.getBoundingClientRect();
      return { x: box.x, y: box.y, height: box.height };
    }),
  );
  // On one line, in reading order: none wrapped under the title. A button
  // on a second line would sit a whole button lower.
  expect(Math.abs(remove.y - gone.y)).toBeLessThan(remove.height / 2);
  expect(Math.abs(play.y - remove.y)).toBeLessThan(remove.height);
  expect(remove.x).toBeGreaterThan(play.x);
  expect(gone.x).toBeGreaterThan(remove.x);
});

test("tells a listener that an administrator downloads only when it may not itself", async ({
  page,
}) => {
  state.canManage = false;
  state.listenerDownloads = true;
  state.directoryAvailable = true;
  await page.goto("/podcasts?view=discover");
  await expect(
    page.getByText("Subscribing adds the show for everybody on this server."),
  ).toBeVisible();
  await expect(
    page.getByText("once an administrator has downloaded them"),
  ).toHaveCount(0);
});
