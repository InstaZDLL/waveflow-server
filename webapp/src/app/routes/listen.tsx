// The listening routes: now playing, the queue, random, radio, podcasts.
import { createRoute } from "@tanstack/react-router";

import { PlayingPage } from "../../pages/listen/playing-page";
import { PodcastsPage } from "../../pages/listen/podcasts-page";
import { QueuePage } from "../../pages/listen/queue-page";
import { RadioPage } from "../../pages/listen/radio-page";
import { RandomPage } from "../../pages/listen/random-page";
import { authedRoute } from "./root";

export const randomRoute = createRoute({
  getParentRoute: () => authedRoute,
  path: "/random",
  component: RandomPage,
});

export const playingRoute = createRoute({
  getParentRoute: () => authedRoute,
  path: "/playing",
  component: PlayingPage,
});

export const queueRoute = createRoute({
  getParentRoute: () => authedRoute,
  path: "/queue",
  component: QueuePage,
});

export const radioRoute = createRoute({
  getParentRoute: () => authedRoute,
  path: "/radio",
  staticData: { layout: "workspace", libraryFree: true },
  component: RadioPage,
});

export const podcastsRoute = createRoute({
  getParentRoute: () => authedRoute,
  path: "/podcasts",
  staticData: { layout: "workspace", libraryFree: true },
  // The channel whose episodes are open, so Back and a reload keep it.
  // And the directory, which is the page's other view (RFC-034).
  validateSearch: (
    search: Record<string, unknown>,
  ): { channel?: string; view?: "discover" } => ({
    channel: typeof search.channel === "string" ? search.channel : undefined,
    view: search.view === "discover" ? "discover" : undefined,
  }),
  component: function PodcastsRoute() {
    const { channel, view } = podcastsRoute.useSearch();
    return <PodcastsPage channel={channel} view={view} />;
  },
});
