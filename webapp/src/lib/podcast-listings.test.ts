import { QueryClient } from "@tanstack/react-query";
import { describe, expect, it } from "vitest";

import {
  type PodcastDirectoryListing,
  type PodcastDirectoryShow,
  withoutRemovedChannels,
} from "../api";
import { PODCAST_DIRECTORY_LISTINGS } from "../api/queries";
import { forgetChannel, markShowFollowed } from "./podcast-listings";

const show = (
  id: number,
  channel_id: string | null = null,
): PodcastDirectoryShow => ({
  id,
  title: `Show ${id}`,
  author: null,
  genre_id: null,
  episode_count: null,
  explicit: null,
  has_artwork: false,
  channel_id,
});

const chart = [...PODCAST_DIRECTORY_LISTINGS, "", null];
const search = [...PODCAST_DIRECTORY_LISTINGS, "night", null];

function held(client: QueryClient, key: unknown[]) {
  return client
    .getQueryData<PodcastDirectoryListing>(key)
    ?.shows.map((entry) => entry.channel_id);
}

describe("the directory listings held", () => {
  it("mark a show followed in each of them, and leave the others' freshness alone", async () => {
    const client = new QueryClient();
    client.setQueryData(chart, { shows: [show(1), show(2)] });
    client.setQueryData(search, { shows: [show(2)] });
    markShowFollowed(client, 2, "channel-2");
    expect(held(client, chart)).toEqual([null, "channel-2"]);
    expect(held(client, search)).toEqual(["channel-2"]);
    expect(client.getQueryState(chart)?.isInvalidated).toBe(false);
    expect(client.getQueryState(search)?.isInvalidated).toBe(false);
  });

  it("keep a listing to be read again after a later subscription wrote into it", async () => {
    const client = new QueryClient();
    client.setQueryData(chart, { shows: [show(1, "channel-1"), show(2)] });
    client.setQueryData(search, { shows: [show(2)] });
    // A channel is removed while no listing is on screen.
    forgetChannel(client, "channel-1");
    expect(held(client, chart)).toEqual([null, null]);
    expect(client.getQueryState(chart)?.isInvalidated).toBe(true);
    expect(client.getQueryState(search)?.isInvalidated).toBe(true);
    // And another show is followed from a search read since.
    client.setQueryData(search, { shows: [show(2)] });
    markShowFollowed(client, 2, "channel-2");
    expect(held(client, chart)).toEqual([null, "channel-2"]);
    expect(client.getQueryState(chart)?.isInvalidated).toBe(true);
    expect(client.getQueryState(search)?.isInvalidated).toBe(false);
  });

  it("mark a show followed again in a listing read before the subscription, once it answers", async () => {
    const client = new QueryClient();
    client.setQueryData(chart, { shows: [show(2)] });
    let answer: (listing: PodcastDirectoryListing) => void = () => {};
    const reading = client
      .fetchQuery({
        queryKey: chart,
        queryFn: () =>
          new Promise<PodcastDirectoryListing>((resolve) => {
            answer = resolve;
          }),
        staleTime: 0,
      })
      .catch(() => null);
    markShowFollowed(client, 2, "channel-2");
    // The answer asked before the subscription arrives after it.
    answer({ shows: [show(2)] });
    await reading;
    expect(held(client, chart)).toEqual(["channel-2"]);
  });

  it("mark a show followed in a listing that answers, late, without it", async () => {
    const client = new QueryClient();
    let answer: (listing: PodcastDirectoryListing) => void = () => {};
    const reading = client.fetchQuery({
      queryKey: search,
      queryFn: () =>
        new Promise<PodcastDirectoryListing>((resolve) => {
          answer = resolve;
        }),
    });
    markShowFollowed(client, 2, "channel-2");
    // Asked before the subscription, answered after it.
    answer({ shows: [show(1), show(2)] });
    await reading;
    await Promise.resolve();
    expect(held(client, search)).toEqual([null, "channel-2"]);
    // Only that answer: one read later is the server's word.
    client.setQueryData(search, { shows: [show(2)] });
    await Promise.resolve();
    expect(held(client, search)).toEqual([null]);
  });

  it("mark nothing in a late listing once the channel was removed", async () => {
    const client = new QueryClient();
    let answer: (listing: PodcastDirectoryListing) => void = () => {};
    const reading = client.fetchQuery({
      queryKey: search,
      queryFn: () =>
        new Promise<PodcastDirectoryListing>((resolve) => {
          answer = resolve;
        }),
    });
    markShowFollowed(client, 2, "channel-removed");
    // Removed while the listing is still on its way.
    forgetChannel(client, "channel-removed");
    answer({ shows: [show(2)] });
    await reading;
    await Promise.resolve();
    expect(held(client, search)).toEqual([null]);
  });

  it("read a listing that answers after a removal without the channel", async () => {
    const client = new QueryClient();
    client.setQueryData(chart, { shows: [show(1, "channel-gone")] });
    forgetChannel(client, "channel-gone");
    // Asked before the removal, answered after it, through the API's read.
    const late = withoutRemovedChannels({
      shows: [show(1, "channel-gone"), show(2, "channel-kept")],
    });
    expect(late.shows.map((entry) => entry.channel_id)).toEqual([
      null,
      "channel-kept",
    ]);
    const untouched = { shows: [show(2, "channel-kept")] };
    expect(withoutRemovedChannels(untouched)).toBe(untouched);
  });

  it("let a listing read for the first time arrive", async () => {
    const client = new QueryClient();
    let answer: (listing: PodcastDirectoryListing) => void = () => {};
    const reading = client.fetchQuery({
      queryKey: search,
      queryFn: () =>
        new Promise<PodcastDirectoryListing>((resolve) => {
          answer = resolve;
        }),
    });
    markShowFollowed(client, 2, "channel-2");
    answer({ shows: [show(2, "channel-2")] });
    await expect(reading).resolves.toEqual({ shows: [show(2, "channel-2")] });
    expect(client.getQueryState(search)?.status).toBe("success");
  });
});
