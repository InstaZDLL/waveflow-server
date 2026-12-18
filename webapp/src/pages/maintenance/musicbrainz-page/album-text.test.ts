import { describe, expect, it } from "vitest";

import { ApiError, type EnrichmentAlbum } from "../../../api";
import {
  actsOn,
  refusal,
  releaseCountry,
  releasePage,
  wouldFill,
} from "./album-text";

const release = {
  id: "1b022e01-4da6-387b-8658-8678046e4cef",
  release_group_id: null,
  title: "Nevermind",
  artist: "Nirvana",
  track_count: 12,
  date: "2011-09-27",
  country: "DE",
  original_release_date: "1991-09-24",
  genres: ["Grunge", "Rock"],
};

function album(over: Partial<EnrichmentAlbum>): EnrichmentAlbum {
  return {
    album_id: "album",
    title: "Nevermind",
    artist: "Nirvana",
    year: 1991,
    artwork_hash: null,
    track_count: 1,
    state: "confident",
    pending_reason: null,
    score: 1,
    paired_tracks: 1,
    named_by_files: false,
    release,
    filled: false,
    accepting: false,
    decided_at: null,
    compared_at: 0,
    outdated: false,
    ...over,
  };
}

describe("what can be decided of an album", () => {
  it("follows its state", () => {
    expect(actsOn(album({}), true)).toEqual(["accept", "reject", "retry"]);
    expect(actsOn(album({ state: "pending" }), true)).toEqual([
      "accept",
      "reject",
      "retry",
    ]);
    // Applied with nothing to fill, it can still be undone.
    expect(actsOn(album({ state: "applied" }), true)).toEqual([
      "undo",
      "retry",
    ]);
    expect(actsOn(album({ state: "rejected" }), true)).toEqual([
      "accept",
      "retry",
    ]);
    expect(actsOn(album({ state: "no_match", release: null }), true)).toEqual([
      "retry",
    ]);
  });

  it("offers nothing that asks MusicBrainz where that is off", () => {
    expect(actsOn(album({}), false)).toEqual(["reject"]);
    expect(actsOn(album({ state: "applied" }), false)).toEqual(["undo"]);
    expect(actsOn(album({ state: "rejected" }), false)).toEqual([]);
  });

  it("offers to take back what an earlier match filled, once", () => {
    expect(actsOn(album({ state: "pending", filled: true }), true)).toEqual([
      "accept",
      "undo",
      "retry",
    ]);
  });
});

describe("what a release gives", () => {
  it("is the first date and the genres, of the fields allowed", () => {
    const all = ["genres", "dates", "covers", "credits"];
    expect(wouldFill(release, all)).toEqual(["1991-09-24", "Grunge", "Rock"]);
    expect(wouldFill(release, ["genres"])).toEqual(["Grunge", "Rock"]);
    expect(wouldFill(release, ["dates"])).toEqual(["1991-09-24"]);
    // Credits are named only of a release that credits somebody: one that
    // credits nobody, or was read before credits were kept, gives none.
    const credited = { ...release, credited_tracks: 3 };
    expect(wouldFill(credited, ["credits"], "track credits")).toEqual([
      "track credits",
    ]);
    expect(wouldFill(credited, all, "track credits")).toEqual([
      "1991-09-24",
      "Grunge",
      "Rock",
      "track credits",
    ]);
    expect(wouldFill(credited, ["genres"], "track credits")).toEqual([
      "Grunge",
      "Rock",
    ]);
    for (const none of [0, null, undefined]) {
      expect(
        wouldFill(
          { ...release, credited_tracks: none },
          ["credits"],
          "track credits",
        ),
      ).toEqual([]);
    }
    expect(
      wouldFill({ ...release, original_release_date: null, genres: [] }, all),
    ).toEqual([]);
  });

  it("names a country, and not the codes for more than one", () => {
    const from = (country: string | null) =>
      releaseCountry({ ...release, country });
    expect(["DE", "XK", "XW", "XE", null].map(from)).toEqual([
      "DE",
      "XK",
      null,
      null,
      null,
    ]);
  });

  it("has a page on MusicBrainz, whatever its identifier holds", () => {
    expect(releasePage(release.id)).toBe(
      "https://musicbrainz.org/release/1b022e01-4da6-387b-8658-8678046e4cef",
    );
    expect(releasePage("../artist")).toBe(
      "https://musicbrainz.org/release/..%2Fartist",
    );
  });
});

it("says why something was not done", () => {
  const of = (status: number, code?: string) =>
    refusal(new ApiError(status, "", code));
  expect(of(409, "enrichment_off")).toBe("mb.off");
  expect(of(409, "enrichment_unfit")).toBe("mb.unfit");
  expect(of(409, "enrichment_moved")).toBe("mb.moved");
  expect(of(409, "enrichment_not_waiting")).toBe("mb.moved");
  expect(of(404)).toBe("mb.moved");
  expect(of(503)).toBe("mb.unreachable");
  expect(of(500)).toBe("mb.failed");
  expect(refusal(new TypeError("offline"))).toBe("mb.failed");
});
