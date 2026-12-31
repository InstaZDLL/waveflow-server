// The overview, the upkeep of a library, and the addresses they had before it.
import { createRoute, redirect } from "@tanstack/react-router";

import {
  AttentionPage,
  isAttentionCategory,
} from "../../pages/maintenance/attention-page";
import { DuplicatesPage } from "../../pages/maintenance/duplicates-page";
import { MissingPage } from "../../pages/maintenance/missing-page";
import {
  isEnrichmentArtistState,
  isEnrichmentState,
  MusicBrainzPage,
} from "../../pages/maintenance/musicbrainz-page";
import { OverviewPage } from "../../pages/maintenance/overview-page";
import {
  isQualityVerdict,
  QualityPage,
} from "../../pages/maintenance/quality-page";
import { RequestsPage } from "../../pages/maintenance/requests-page";
import { manageRoute } from "./manage";
import { authedRoute } from "./root";

/** The upkeep of a library, under Manage's frame and beside its rail. */
export const maintenanceRoute = createRoute({
  getParentRoute: () => manageRoute,
  path: "/maintenance",
});

/** What the upkeep comes to, and the server's state: Manage's first page. */
export const maintenanceIndexRoute = createRoute({
  getParentRoute: () => maintenanceRoute,
  path: "/",
  component: OverviewPage,
});

const validateAttentionSearch = (search: Record<string, unknown>) => ({
  category: isAttentionCategory(search.category) ? search.category : undefined,
});

const validateQualitySearch = (search: Record<string, unknown>) => ({
  verdict: isQualityVerdict(search.verdict) ? search.verdict : undefined,
});

// The open list is a search parameter, so a list can be linked to and the
// back button walks between them.
export const attentionRoute = createRoute({
  getParentRoute: () => maintenanceRoute,
  path: "/attention",
  validateSearch: validateAttentionSearch,
  component: function AttentionRoute() {
    const { category } = attentionRoute.useSearch();
    return <AttentionPage category={category} />;
  },
});

export const missingRoute = createRoute({
  getParentRoute: () => maintenanceRoute,
  path: "/missing",
  component: MissingPage,
});

// The verdict filter is a search parameter, so a filtered list can be linked
// to, as the lists of "Needs attention" can.
export const qualityRoute = createRoute({
  getParentRoute: () => maintenanceRoute,
  path: "/quality",
  validateSearch: validateQualitySearch,
  component: function QualityRoute() {
    const { verdict } = qualityRoute.useSearch();
    return <QualityPage verdict={verdict} />;
  },
});

export const duplicatesRoute = createRoute({
  getParentRoute: () => maintenanceRoute,
  path: "/duplicates",
  component: DuplicatesPage,
});

export const requestsRoute = createRoute({
  getParentRoute: () => maintenanceRoute,
  path: "/requests",
  component: RequestsPage,
});

// The open list is a search parameter here too. The one it opens on is left
// out of the address.
export const musicbrainzRoute = createRoute({
  getParentRoute: () => maintenanceRoute,
  path: "/musicbrainz",
  validateSearch: (
    search: Record<string, unknown>,
  ): { of?: "artists"; state?: string } => {
    // The artists are a list of their own, with states of their own.
    const artists = search.of === "artists";
    const known = artists ? isEnrichmentArtistState : isEnrichmentState;
    return {
      of: artists ? "artists" : undefined,
      state: known(search.state) ? search.state : undefined,
    };
  },
  component: function MusicBrainzRoute() {
    const { of, state } = musicbrainzRoute.useSearch();
    return (
      <MusicBrainzPage
        shown={
          of === "artists"
            ? {
                of,
                state: isEnrichmentArtistState(state) ? state : "pending",
              }
            : {
                of: "albums",
                state: isEnrichmentState(state) ? state : "confident",
              }
        }
      />
    );
  },
});

// Their addresses before they moved under Maintenance, redirected as the
// Settings pages' are: the open list or verdict filter comes along, and the
// redirect replaces its own history entry.
export const legacyAttentionRoute = createRoute({
  getParentRoute: () => authedRoute,
  path: "/attention",
  validateSearch: validateAttentionSearch,
  beforeLoad: ({ search }) => {
    throw redirect({ to: "/maintenance/attention", search, replace: true });
  },
});

export const legacyMissingRoute = createRoute({
  getParentRoute: () => authedRoute,
  path: "/missing",
  beforeLoad: () => {
    throw redirect({ to: "/maintenance/missing", replace: true });
  },
});

export const legacyQualityRoute = createRoute({
  getParentRoute: () => authedRoute,
  path: "/quality",
  validateSearch: validateQualitySearch,
  beforeLoad: ({ search }) => {
    throw redirect({ to: "/maintenance/quality", search, replace: true });
  },
});
