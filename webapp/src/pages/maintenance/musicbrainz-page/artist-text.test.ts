import { describe, expect, it } from "vitest";

import { ApiError, type EnrichmentArtist } from "../../../api";
import { artistActs, artistRefusal } from "./artist-text";

const candidate = {
  id: "5b11f4ce-a62d-471e-81fc-a69a8278c7da",
  name: "Nirvana",
  disambiguation: "90s US grunge band",
  kind: "Group",
  country: "US",
  area: null,
  begin_date: "1987",
  end_date: "1994",
  genres: [],
};

function artist(over: Partial<EnrichmentArtist>): EnrichmentArtist {
  return {
    artist_id: "artist",
    name: "Nirvana",
    state: "pending",
    candidate,
    album_evidence: 0,
    named_by_files: false,
    score: 0.9,
    compared_at: 0,
    updated_at: 0,
    decided_at: null,
    ...over,
  };
}

describe("what can be decided of an artist", () => {
  it("offers each state its own acts", () => {
    expect(artistActs(artist({}), true)).toEqual(["accept", "reject", "retry"]);
    expect(artistActs(artist({ state: "accepted" }), true)).toEqual([
      "undo",
      "retry",
    ]);
    expect(artistActs(artist({ state: "rejected" }), true)).toEqual([
      "accept",
      "retry",
    ]);
    expect(
      artistActs(artist({ state: "no_match", candidate: null }), true),
    ).toEqual(["retry"]);
  });

  it("offers nothing that asks MusicBrainz where it may not be asked", () => {
    expect(artistActs(artist({}), false)).toEqual(["reject"]);
    expect(artistActs(artist({ state: "accepted" }), false)).toEqual(["undo"]);
    expect(artistActs(artist({ state: "rejected" }), false)).toEqual([]);
    expect(
      artistActs(artist({ state: "no_match", candidate: null }), false),
    ).toEqual([]);
  });

  it("never accepts a row that names no candidate", () => {
    for (const state of ["pending", "accepted", "rejected"] as const) {
      expect(artistActs(artist({ state, candidate: null }), true)).toEqual([
        "retry",
      ]);
    }
  });
});

describe("what a refusal says of an artist", () => {
  const refused = (status: number, code: string) =>
    artistRefusal(new ApiError(status, code, code));

  it("names the artist, not an album", () => {
    expect(refused(409, "enrichment_moved")).toBe("mb.artists.moved");
    expect(refused(404, "not_found")).toBe("mb.artists.moved");
    expect(refused(409, "enrichment_unfit")).toBe("mb.artists.unfit");
  });

  it("keeps what is the same for both", () => {
    expect(refused(409, "enrichment_off")).toBe("mb.off");
    expect(refused(503, "unavailable")).toBe("mb.unreachable");
    expect(refused(500, "internal")).toBe("mb.failed");
    expect(artistRefusal(new Error("offline"))).toBe("mb.failed");
  });
});
