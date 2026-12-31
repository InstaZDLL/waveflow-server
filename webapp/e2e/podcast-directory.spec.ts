// The podcast directory (RFC-034): the Discover view of the Podcasts page.

import { expect, test } from "@playwright/test";

import { expectNoWcagViolations } from "./fixtures/accessibility";
import {
  directoryShow,
  resetAndMockSmartAndPodcastApi,
  state,
} from "./fixtures/smart-playlists-and-podcasts";

test.beforeEach(async ({ page }) => {
  await resetAndMockSmartAndPodcastApi({ page });
  state.directoryAvailable = true;
  state.directoryShows = [
    directoryShow(101, "Night Shift"),
    directoryShow(102, "Morning Code", { genre_id: 1318, explicit: true }),
    directoryShow(103, "The Daily Brief", {
      genre_id: 1489,
      author: null,
      episode_count: null,
    }),
  ];
});

test("an account that manages nothing subscribes from the directory, for everybody", async ({
  page,
}) => {
  state.canManage = false;
  await page.goto("/podcasts");
  await expect(page.getByText("No podcasts yet.")).toBeVisible();
  // The feed field stays the managers'; the directory is everybody's.
  await expect(page.getByLabel("Feed address")).toHaveCount(0);
  await page.getByRole("button", { name: "Discover" }).click();
  await expect(page).toHaveURL(/view=discover/);
  // The chart of the server's country, named in the reader's language.
  await expect(
    page.getByRole("heading", { name: "Top shows in France" }),
  ).toBeVisible();
  await expect.poll(() => state.directoryAsks).toEqual(["chart"]);

  const shows = page.getByRole("list", { name: "Shows in the directory" });
  const night = shows.getByRole("listitem").filter({ hasText: "Night Shift" });
  await expect(night).toContainText("The Suite · 12 episodes");
  await expect(
    shows.getByRole("listitem").filter({ hasText: "Morning Code" }),
  ).toContainText("explicit");
  // What the directory did not say is not made up.
  await expect(
    shows.getByRole("listitem").filter({ hasText: "The Daily Brief" }),
  ).not.toContainText("episode");

  // Said before the button, and read with it: the show is for everybody, and
  // this account plays only what an administrator downloaded.
  const subscribe = night.getByRole("button", {
    name: "Subscribe to Night Shift",
  });
  await expect(subscribe).toHaveAccessibleDescription(
    "Subscribing adds the show for everybody on this server. Its episodes can be played once an administrator has downloaded them.",
  );
  await expectNoWcagViolations(page);
  await subscribe.click();
  await expect.poll(() => state.podcastWrites).toEqual(["follow 101"]);
  // And said again once it is done.
  await expect(
    page.locator(".podcast-directory").getByRole("status"),
  ).toContainText(
    "Night Shift is now followed by this server, for every account. Its episodes can be played once an administrator has downloaded them.",
  );
  // The list shown says so without asking the directory again.
  expect(state.directoryAsks).toEqual(["chart"]);
  await night.getByRole("button", { name: "Open Night Shift" }).click();
  await expect(page).toHaveURL(/channel=channel-show-101/);
  await expect(
    page.locator(".podcast-episodes").getByRole("heading", {
      name: "Night Shift",
    }),
  ).toBeVisible();
  // No download is offered to an account that may not ask for one.
  await expect(page.getByRole("button", { name: "Download" })).toHaveCount(0);
});

test("a show's picture comes through the server, and only for a show that has one", async ({
  page,
}) => {
  state.directoryShows = [
    directoryShow(101, "Night Shift", { has_artwork: true }),
    directoryShow(102, "Morning Code"),
  ];
  await page.goto("/podcasts?view=discover");
  const shows = page.getByRole("list", { name: "Shows in the directory" });
  await expect(
    shows
      .getByRole("listitem")
      .filter({ hasText: "Night Shift" })
      .locator("img"),
  ).toBeVisible();
  await expect(
    shows
      .getByRole("listitem")
      .filter({ hasText: "Morning Code" })
      .locator("img"),
  ).toHaveCount(0);
  expect(state.directoryAsks).toEqual(["chart", "artwork 101"]);
});

test("opens a show another account followed since the page was read", async ({
  page,
}) => {
  state.directoryShows = [
    directoryShow(101, "Night Shift", { channel_id: "channel-elsewhere" }),
  ];
  state.channels = [
    {
      id: "channel-first",
      title: "An Earlier Show",
      artwork_hash: null,
      status: "completed",
      error: null,
      episode_count: 0,
      episodes: [],
    },
  ];
  await page.goto("/podcasts?view=discover");
  const open = page.getByRole("button", { name: "Open Night Shift" });
  await expect(open).toBeVisible();
  // Followed elsewhere, after this page read the channels.
  state.channels = [
    ...state.channels,
    {
      id: "channel-elsewhere",
      title: "Night Shift",
      description: null,
      artwork_hash: null,
      status: "completed",
      error: null,
      episode_count: 0,
      episodes: [],
    },
  ];
  await open.click();
  await expect(
    page.locator(".podcast-episodes").getByRole("heading", {
      name: "Night Shift",
    }),
  ).toBeVisible();
});

test("a manager is not told to wait for an administrator", async ({ page }) => {
  await page.goto("/podcasts?view=discover");
  const subscribe = page.getByRole("button", {
    name: "Subscribe to Night Shift",
  });
  await expect(subscribe).toHaveAccessibleDescription(
    "Subscribing adds the show for everybody on this server.",
  );
  await subscribe.click();
  await expect(
    page.locator(".podcast-directory").getByRole("status"),
  ).toContainText(
    "Night Shift is now followed by this server, for every account.",
  );
  await expect(
    page.locator(".podcast-directory").getByRole("status"),
  ).not.toContainText("administrator");
});

test("a show followed from a search is followed in the chart, until it is removed", async ({
  page,
}) => {
  await page.goto("/podcasts?view=discover");
  const directory = page.locator(".podcast-directory");
  await expect(
    directory.getByRole("button", { name: "Subscribe to Night Shift" }),
  ).toBeVisible();
  await page.getByLabel("Search shows").fill("night");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Shows found for “night”" }),
  ).toBeVisible();
  await directory
    .getByRole("button", { name: "Subscribe to Night Shift" })
    .click();
  await expect(directory.getByRole("status")).toContainText("Night Shift");
  // The chart was read before the subscription, and is not read again.
  await page.getByRole("button", { name: "Back to the top shows" }).click();
  await expect(
    directory.getByRole("button", { name: "Open Night Shift" }),
  ).toBeVisible();
  expect(state.directoryAsks).toEqual(["chart", "search night"]);

  // Removed from the shows, it is offered again rather than opened.
  await page.getByRole("button", { name: "Shows", exact: true }).click();
  await page.getByRole("button", { name: "Actions for Night Shift" }).click();
  await page.getByRole("menuitem", { name: "Unsubscribe" }).click();
  await expect(page.getByText("No podcasts yet.")).toBeVisible();
  await page.getByRole("button", { name: "Discover" }).click();
  await expect(
    directory.getByRole("button", { name: "Subscribe to Night Shift" }),
  ).toBeVisible();
});

test("searches the directory, and narrows the chart to a genre", async ({
  page,
}) => {
  await page.goto("/podcasts?view=discover");
  const shows = page.getByRole("list", { name: "Shows in the directory" });
  await expect(shows.getByRole("listitem")).toHaveCount(3);
  await page.getByLabel("Search shows").fill("  night ");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Shows found for “night”" }),
  ).toBeVisible();
  await expect(shows.getByRole("listitem")).toHaveCount(1);
  expect(state.directoryAsks).toEqual(["chart", "search night"]);

  // The chart again, from memory: nothing more is asked of the directory.
  await page.getByRole("button", { name: "Back to the top shows" }).click();
  await expect(shows.getByRole("listitem")).toHaveCount(3);
  expect(state.directoryAsks).toEqual(["chart", "search night"]);

  // The genres the server names, under the names this client gives them.
  const genre = page.getByLabel("Genre");
  await expect(genre.getByRole("option")).toHaveText([
    "All genres",
    "Music",
    "News",
    "Technology",
  ]);
  await genre.selectOption({ label: "Technology" });
  await expect(shows.getByRole("listitem")).toHaveCount(1);
  await expect(shows).toContainText("Morning Code");
  expect(state.directoryAsks).toEqual(["chart", "search night", "chart 1318"]);

  await page.getByLabel("Search shows").fill("zzz");
  await page.getByRole("button", { name: "Search", exact: true }).click();
  await expect(page.getByText("No show found.")).toBeVisible();
});

test("says why a subscription was refused, and keeps the show to subscribe to", async ({
  page,
}) => {
  state.canManage = false;
  await page.goto("/podcasts?view=discover");
  const subscribe = page.getByRole("button", {
    name: "Subscribe to Night Shift",
  });
  for (const [refusal, sentence] of [
    [
      { status: 409, code: "podcast_account_full" },
      "You have added as many podcasts as one account may.",
    ],
    [
      { status: 409, code: "podcast_list_full" },
      "The list of podcasts is full. An administrator has to remove one first.",
    ],
    [
      { status: 429, code: "podcast_subscriptions_spent" },
      "No more podcasts can be added this hour. Try again later.",
    ],
    [
      { status: 409, code: "conflict" },
      "The show changed its feed while it was being added. Try again.",
    ],
  ] as const) {
    state.directoryRefusal = refusal;
    await subscribe.click();
    await expect(
      page.locator(".podcast-directory").getByRole("alert"),
    ).toHaveText(sentence);
  }
  state.directoryRefusal = null;
  await subscribe.click();
  await expect.poll(() => state.podcastWrites).toEqual(["follow 101"]);
  await expect(
    page.locator(".podcast-directory").getByRole("alert"),
  ).toHaveCount(0);
});

test("draws a long chart as a window of it", async ({ page }) => {
  state.directoryShows = Array.from({ length: 200 }, (_, index) =>
    directoryShow(1000 + index, `Show ${index + 1}`),
  );
  await page.goto("/podcasts?view=discover");
  const shows = page.getByRole("list", { name: "Shows in the directory" });
  await expect(shows.getByText("Show 1", { exact: true })).toBeVisible();
  // Each drawn show says which it is of how many; the rest is room.
  const first = shows.locator("li[data-item]").first();
  await expect(first).toHaveAttribute("aria-setsize", "200");
  expect(await shows.locator("li[data-item]").count()).toBeLessThan(100);
});

test("offers no directory while the server says it has none", async ({
  page,
}) => {
  state.directoryAvailable = false;
  await page.goto("/podcasts?view=discover");
  await expect(page.getByText("No podcasts yet.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Discover" })).toHaveCount(0);
  expect(state.directoryAsks).toEqual([]);
});
