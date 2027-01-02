import { describe, expect, it } from "vitest";

import { NOT_HELD, offered, pressOf, ticked } from "./playlist-picks";

describe("ticked", () => {
  it("is on for all of the tracks, half for some, off for none", () => {
    expect(ticked(NOT_HELD, 3)).toBe(false);
    expect(ticked({ held: 2, added: [] }, 3)).toBe("mixed");
    expect(ticked({ held: 3, added: [] }, 3)).toBe(true);
  });
});

describe("pressOf", () => {
  it("is a plain switch for one track", () => {
    expect(pressOf(NOT_HELD, ["a"])).toEqual({ add: true });
    expect(pressOf({ held: 1, added: [] }, ["a"])).toEqual({
      add: false,
      tracks: ["a"],
    });
  });

  it("adds what is missing of several", () => {
    expect(pressOf(NOT_HELD, ["a", "b"])).toEqual({ add: true });
    expect(pressOf({ held: 1, added: [] }, ["a", "b"])).toEqual({ add: true });
  });

  it("takes back what this window added, and not what was there before", () => {
    expect(pressOf({ held: 2, added: ["b"] }, ["a", "b"])).toEqual({
      add: false,
      tracks: ["b"],
    });
    expect(pressOf({ held: 2, added: [] }, ["a", "b"])).toBeNull();
  });

  it("does nothing for an album with no track left", () => {
    expect(pressOf(NOT_HELD, [])).toBeNull();
  });
});

describe("offered", () => {
  const list = [
    { id: "old", created_at: 1 },
    { id: "made", created_at: 4 },
    { id: "recent", created_at: 2 },
    { id: "first", created_at: 9 },
  ];

  it("leads with what was made since, then the last changed", () => {
    const changedAt = new Map([
      ["old", 10],
      ["recent", 20],
    ]);
    expect(offered(list, changedAt).map((entry) => entry.id)).toEqual([
      "first",
      "made",
      "recent",
      "old",
    ]);
  });

  it("keeps the place of those changed at once, however they are listed", () => {
    const one = { id: "a", created_at: 1 };
    const other = { id: "b", created_at: 1 };
    const changedAt = new Map([
      ["a", 10],
      ["b", 10],
    ]);
    expect(offered([one, other], changedAt)).toEqual([one, other]);
    expect(offered([other, one], changedAt)).toEqual([one, other]);
  });
});
