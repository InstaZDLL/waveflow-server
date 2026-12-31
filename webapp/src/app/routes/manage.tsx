// Manage: the area's frame, and its pages that are not upkeep of a library's
// files — those are in `maintenance.tsx`, under the same frame.
import { createRoute, redirect } from "@tanstack/react-router";

import { currentUser } from "../../api";
import { ManageFrame } from "../../pages/manage/manage-frame";
import { AccountsPage } from "../../pages/manage/server-pages/accounts-page";
import { ActivityPage } from "../../pages/manage/server-pages/activity";
import { LibrariesPage } from "../../pages/manage/server-pages/libraries-page";
import { UpdatesPage } from "../../pages/manage/server-pages/updates";
import { WorkersPage } from "../../pages/manage/server-pages/workers";
import { UploadPage } from "../../pages/manage/upload-page";
import { authedRoute } from "./root";

/**
 * The area, without an address of its own: `/maintenance`, `/settings/upload`
 * and `/settings/admin` are bookmarked and named in the guides, so they stay,
 * and what they share is this frame and the rail the shell draws beside it.
 */
export const manageRoute = createRoute({
  getParentRoute: () => authedRoute,
  id: "manage",
  // Every page of the area inherits both: a child route's match carries its
  // own static data, but the frame's match is in the list beside it.
  staticData: { layout: "workspace", area: "manage" },
  component: ManageFrame,
});

export const uploadRoute = createRoute({
  getParentRoute: () => manageRoute,
  path: "/settings/upload",
  // A filed folder to put what is received into (RFC-012 decision 7).
  validateSearch: (search: Record<string, unknown>): { folder?: string } => ({
    folder: typeof search.folder === "string" ? search.folder : undefined,
  }),
  component: function UploadRoute() {
    const { folder } = uploadRoute.useSearch();
    return <UploadPage folder={folder} />;
  },
});

/** The server's pages, an administrator's: anyone else is sent home. */
export const adminRoute = createRoute({
  getParentRoute: () => manageRoute,
  path: "/settings/admin",
  beforeLoad: () => {
    if (currentUser()?.role !== "admin") throw redirect({ to: "/" });
  },
});

// The administration was one page at this address. Its libraries are what
// the address opens now, being what the guides send somebody there for.
export const librariesRoute = createRoute({
  getParentRoute: () => adminRoute,
  path: "/",
  component: LibrariesPage,
});

export const accountsRoute = createRoute({
  getParentRoute: () => adminRoute,
  path: "/accounts",
  component: AccountsPage,
});

export const activityRoute = createRoute({
  getParentRoute: () => adminRoute,
  path: "/activity",
  component: ActivityPage,
});

export const updatesRoute = createRoute({
  getParentRoute: () => adminRoute,
  path: "/updates",
  component: UpdatesPage,
});

export const workersRoute = createRoute({
  getParentRoute: () => adminRoute,
  path: "/workers",
  component: WorkersPage,
});
