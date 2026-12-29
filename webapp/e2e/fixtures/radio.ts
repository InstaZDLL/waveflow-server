// A station and a queue served together, and a live station's elements.

import type { Page, Route } from "@playwright/test";

import { silentWav } from "./media";
import { onPhoneNavigation } from "./navigation";
import { mock } from "./state";

/**
 * Moves within the client, as a click on its navigation does — never by
 * loading a page, which would start the player over and prove nothing about
 * what survives a navigation.
 */
export async function navigateWithin(page: Page, name: string) {
  // A place the rail and the sheet do not list is a tile of the Explore
  // page, one step further.
  const throughExplore = async () => {
    await page
      .locator(".explore-grid")
      .getByRole("link", { name, exact: true })
      .click();
  };
  if (!(await onPhoneNavigation(page))) {
    const sidebar = page.locator(".sidebar");
    const row = sidebar.getByRole("link", { name, exact: true });
    if (await row.count()) {
      await row.click();
      return;
    }
    await sidebar.getByRole("link", { name: "Explore", exact: true }).click();
    await throughExplore();
    return;
  }
  const bar = page.locator(".mobile-navigation");
  const direct = bar.getByRole("link", { name, exact: true });
  if (await direct.count()) {
    await direct.click();
    return;
  }
  await bar.getByRole("button", { name: "More" }).click();
  const sheet = page.getByRole("dialog");
  const listed = sheet.getByRole("link", { name, exact: true });
  if (await listed.count()) {
    await listed.click();
    return;
  }
  await sheet.getByRole("link", { name: "Explore", exact: true }).click();
  await throughExplore();
}

export const NOVA = "https://nova.example.org/live";

/**
 * A station on another origin that plays, a queue whose tracks play, and a
 * record of every element asked to play and every element the ReplayGain
 * graph claimed — none of them is in the document, so this is the only way
 * to reach them. ReplayGain is on, so the graph exists to claim something.
 */
export async function serveStationAndQueue(page: Page) {
  await page.addInitScript(() => {
    localStorage.setItem(
      "waveflow.replayGain",
      JSON.stringify({ mode: "album", preampDb: 0 }),
    );
    const record = window as unknown as {
      __played: Set<HTMLMediaElement>;
      __claimed: Set<HTMLMediaElement>;
    };
    record.__played = new Set();
    record.__claimed = new Set();
    const play = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () {
      record.__played.add(this);
      return play.call(this);
    };
    const claim = AudioContext.prototype.createMediaElementSource;
    AudioContext.prototype.createMediaElementSource = function (element) {
      record.__claimed.add(element);
      return claim.call(this, element);
    };
  });
  mock.stations = [
    {
      id: "station-1",
      name: "Radio Nova",
      stream_url: NOVA,
      homepage_url: null,
      image_url: null,
      artwork_hash: null,
      created_at: 1_700_000_000_000,
      updated_at: 1_700_000_000_000,
    },
  ];
  const audio = silentWav(60);
  // Served with no CORS header at all, as most stations are: an element plays
  // it, and a MediaElementSource would turn it to silence.
  await page.route(`${NOVA}**`, (route) =>
    route.fulfill({ body: audio, headers: { "content-type": "audio/wav" } }),
  );
  await page.route("**/api/v2/tracks/*/stream-ticket", (route) => {
    const trackId = new URL(route.request().url()).pathname.split("/")[4];
    return route.fulfill({
      json: {
        url: `/api/v2/stream/ticket-${trackId}`,
        expires_at: Date.now() + 60_000,
      },
    });
  });
  await page.route("**/api/v2/stream/*", (route) =>
    route.fulfill({ body: audio, headers: { "content-type": "audio/wav" } }),
  );
}

/** What the station's element and the queue's are doing, as seen now. */
export function elements(page: Page) {
  return page.evaluate((nova) => {
    const record = window as unknown as {
      __played: Set<HTMLMediaElement>;
      __claimed: Set<HTMLMediaElement>;
      __station?: HTMLMediaElement;
    };
    const played = [...record.__played];
    // Found by its source while it has one, and kept: stopping a station lets
    // go of its source, and the element must still be found afterwards.
    record.__station ??= played.find((element) => element.currentSrc === nova);
    const station = record.__station;
    const queue = played.find((element) =>
      element.currentSrc.includes("/api/v2/stream/ticket-"),
    );
    return {
      station: station
        ? {
            paused: station.paused,
            time: station.currentTime,
            source: station.currentSrc,
            claimed: record.__claimed.has(station),
          }
        : null,
      queue: queue
        ? {
            paused: queue.paused,
            source: queue.currentSrc,
            claimed: record.__claimed.has(queue),
          }
        : null,
      claims: record.__claimed.size,
    };
  }, NOVA);
}

const FIP_ID = "96062a7b-0601-11e8-ae97-52543be04c81";
const LIVE_ID = "960c9e2f-0601-11e8-ae97-52543be04c81";
const MORE_ID = "9617a958-0601-11e8-ae97-52543be04c81";
export const FIP = "https://icecast.example.org/fip-hifi.aac";

/**
 * The radio directory, switched on: a first page that has more, a second one,
 * two tags and a country. Every station request is recorded as it arrived,
 * and an add makes the same station the list then holds.
 *
 * HLS is made unplayable here whatever the browser, so the test settles the
 * marking rather than which engine Playwright happens to run.
 *
 * `failOnce` names what the directory refuses the next time it is asked —
 * `status`, `tags`, `stations` for the first page or `more` for the second —
 * with a 503, as a directory that did not answer is passed on; the time
 * after, it answers. `changed` refuses the next add with a 412, as a station
 * the directory moved since it was shown, and `spent` the next first page
 * with a 429, as an account past its hour's questions. `addedWith` holds the address each
 * add was sent with.
 */
export async function serveRadioDirectory(page: Page) {
  await page.addInitScript(() => {
    const canPlay = HTMLMediaElement.prototype.canPlayType;
    HTMLMediaElement.prototype.canPlayType = function (type) {
      return type === "application/vnd.apple.mpegurl"
        ? ""
        : canPlay.call(this, type);
    };
  });
  const asked: string[] = [];
  const added: string[] = [];
  const addedWith: (string | undefined)[] = [];
  type Failure = "status" | "tags" | "stations" | "more" | "changed" | "spent";
  const failOnce = new Set<Failure>();
  const refused = async (route: Route, what: Failure) => {
    if (!failOnce.delete(what)) return false;
    const [status, error] =
      what === "changed"
        ? [412, "radio_directory_station_changed"]
        : what === "spent"
          ? [429, "radio_directory_budget_spent"]
          : [503, "radio_directory_unavailable"];
    await route.fulfill({ status, json: { error } });
    return true;
  };
  const station = (id: string, name: string, stream: string, hls = false) => ({
    id,
    name,
    stream_url: stream,
    homepage_url: null,
    image_url: null,
    country_code: "FR",
    tags: ["jazz", "eclectic"],
    codec: "AAC",
    bitrate: 192,
    hls,
  });
  const first = [
    station(FIP_ID, "FIP", FIP),
    station(LIVE_ID, "Live HLS", "https://hls.example.org/live.m3u8", true),
  ];
  const moreJazz = station(MORE_ID, "More Jazz", "https://more.example.org/s");
  await page.route("**/api/v2/radio/directory**", async (route) => {
    const url = new URL(route.request().url());
    const path = url.pathname.slice("/api/v2/radio/directory".length);
    if (path === "") {
      if (await refused(route, "status")) return;
      await route.fulfill({ json: { enabled: true } });
    } else if (path === "/tags") {
      if (await refused(route, "tags")) return;
      await route.fulfill({
        json: [
          { name: "jazz", station_count: 400 },
          { name: "rock", station_count: 300 },
        ],
      });
    } else if (path === "/countries") {
      await route.fulfill({
        json: [
          { code: "FR", name: "France", station_count: 300 },
          // The longest name the directory gives: wider than a phone.
          {
            code: "GB",
            name: "The United Kingdom Of Great Britain And Northern Ireland",
            station_count: 200,
          },
        ],
      });
    } else if (path === "/stations") {
      asked.push(url.search);
      const more = url.searchParams.get("offset") === "50";
      if (await refused(route, more ? "more" : "stations")) return;
      if (!more && (await refused(route, "spent"))) return;
      await route.fulfill({
        json: more
          ? { stations: [moreJazz], has_more: false }
          : { stations: first, has_more: true },
      });
    } else if (route.request().method() === "POST") {
      const id = path.slice("/stations/".length);
      addedWith.push(route.request().postDataJSON()?.stream_url);
      if (await refused(route, "changed")) return;
      added.push(id);
      const found = [...first, moreJazz].find(
        (candidate) => candidate.id === id,
      );
      const created = {
        id: `station-${mock.stations.length + 1}`,
        name: found?.name ?? "?",
        stream_url: found?.stream_url ?? "",
        homepage_url: null,
        image_url: null,
        artwork_hash: null,
        created_at: 1_700_000_000_000,
        updated_at: 1_700_000_000_000,
      };
      mock.stations = [...mock.stations, created];
      await route.fulfill({ status: 201, json: created });
    } else {
      await route.fulfill({ status: 404, json: { error: "not found" } });
    }
  });
  return { asked, added, addedWith, failOnce, fipId: FIP_ID };
}
