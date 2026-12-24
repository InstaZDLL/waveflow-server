import { afterEach, describe, expect, it, vi } from "vitest";

import {
  getPodcastDirectoryChart,
  noteChannelRemoved,
  searchPodcastDirectory,
} from "./index";

const listed = (id: number, channel_id: string | null) => ({
  id,
  title: `Show ${id}`,
  author: null,
  genre_id: null,
  episode_count: null,
  explicit: null,
  has_artwork: false,
  channel_id,
});

/** Answers every request with `answer` and keeps the addresses asked. */
function stub(answer: unknown): string[] {
  const asked: string[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: RequestInfo | URL) => {
      asked.push(String(input));
      return new Response(JSON.stringify(answer), {
        status: 200,
        headers: { "Content-Type": "application/json" },
      });
    }),
  );
  return asked;
}

afterEach(() => vi.unstubAllGlobals());

describe("the podcast directory's listings", () => {
  it("ask for a term, the country's chart, or a genre's", async () => {
    const asked = stub({ shows: [] });
    await searchPodcastDirectory("night & day");
    await getPodcastDirectoryChart(null);
    await getPodcastDirectoryChart(1310);
    expect(asked.map((url) => url.replace(/^.*\/api\/v2/, ""))).toEqual([
      "/podcasts/directory/search?term=night%20%26%20day",
      "/podcasts/directory/chart",
      "/podcasts/directory/chart?genre=1310",
    ]);
  });

  it("are read without a channel this client removed, even answered after it", async () => {
    stub({
      shows: [listed(1, "channel-api-gone"), listed(2, "channel-api-kept")],
    });
    const before = await getPodcastDirectoryChart(null);
    expect(before.shows.map((show) => show.channel_id)).toEqual([
      "channel-api-gone",
      "channel-api-kept",
    ]);
    noteChannelRemoved("channel-api-gone");
    // The server's memory, or an answer already on its way, still names it.
    for (const late of [
      await getPodcastDirectoryChart(null),
      await searchPodcastDirectory("show"),
    ]) {
      expect(late.shows.map((show) => show.channel_id)).toEqual([
        null,
        "channel-api-kept",
      ]);
    }
  });
});
