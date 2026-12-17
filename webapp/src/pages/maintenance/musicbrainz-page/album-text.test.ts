import { describe, expect, it } from "vitest";

import { ApiError, type EnrichmentAlbum } from "../../../api";
import { actsOn, refusal, releasePage, wouldFill } from "./album-text";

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
    expect(actsOn(album({}))).toEqual(["accept", "reject", "retry"]);
    expect(actsOn(album({ state: "pending" }))).toEqual([
      "accept",
      "reject",
      "retry",
    ]);
    // Applied with nothing to fill, it can still be undone.
    expect(actsOn(album({ state: "applied" }))).toEqual(["undo", "retry"]);
    expect(actsOn(album({ state: "rejected" }))).toEqual(["accept", "retry"]);
    expect(actsOn(album({ state: "no_match", release: null }))).toEqual([
      "retry",
    ]);
  });

  it("offers to take back what an earlier match filled, once", () => {
    expect(actsOn(album({ state: "pending", filled: true }))).toEqual([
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
    expect(
      wouldFill({ ...release, original_release_date: null, genres: [] }, all),
    ).toEqual([]);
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
