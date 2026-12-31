import { describe, expect, it } from "vitest";

import type { Library } from "../api";
import { manageEntries } from "./manage-entries";

const library = (role: Library["role"], accepts_uploads = false): Library => ({
  id: "library-1",
  name: "Ma musique",
  visibility: "private",
  role,
  accepts_uploads,
  accepts_canvas: false,
  file_from_disk: false,
  follow_links: false,
  events_cursor: 0,
  last_scan_started_at: null,
  last_scan_completed_at: null,
});

const places = (held: Library | null, role: string) =>
  manageEntries(held, role).map((entry) => entry.to);

const UPKEEP = [
  "/maintenance/attention",
  "/maintenance/missing",
  "/maintenance/quality",
  "/maintenance/duplicates",
  "/maintenance/requests",
  "/maintenance/musicbrainz",
];
const SERVER = [
  "/settings/admin",
  "/settings/admin/accounts",
  "/settings/admin/activity",
  "/settings/admin/updates",
  "/settings/admin/workers",
];

describe("the places of Manage", () => {
  it("gives a listener none, in a library or without one", () => {
    expect(places(library("listener", true), "user")).toEqual([]);
    expect(places(null, "user")).toEqual([]);
  });

  it("gives an owner and a manager the library's upkeep", () => {
    for (const role of ["owner", "manager"] as const) {
      expect(places(library(role), "user")).toEqual([
        "/maintenance",
        ...UPKEEP,
      ]);
    }
  });

  it("offers uploads only where the library takes files", () => {
    expect(places(library("owner", true), "user")).toContain(
      "/settings/upload",
    );
    expect(places(library("owner"), "user")).not.toContain("/settings/upload");
  });

  it("gives an administrator the server, and of a library only what is theirs", () => {
    expect(places(null, "admin")).toEqual(["/maintenance", ...SERVER]);
    expect(places(library("listener"), "admin")).toEqual([
      "/maintenance",
      "/maintenance/missing",
      "/maintenance/quality",
      ...SERVER,
    ]);
  });
});
