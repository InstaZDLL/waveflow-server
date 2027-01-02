import { describe, expect, it } from "vitest";

import { edgeScroll, landing, sameRows } from "./row-reorder";

/** Moves `from` to `to` as the server does: taken out, then put back. */
function moved(list: string[], from: number, to: number): string[] {
  const next = [...list];
  const [entry] = next.splice(from, 1);
  next.splice(to, 0, entry);
  return next;
}

describe("sameRows", () => {
  it("holds a drag while the list is read again unchanged", () => {
    // Another array each render, and the same rows in it.
    expect(sameRows(["a#0", "b#0", "c#0"], ["a#0", "b#0", "c#0"])).toBe(true);
    expect(sameRows([], [])).toBe(true);
  });

  it("ends it when a row is added, taken or moved", () => {
    const picked = ["a#0", "b#0", "c#0"];
    expect(sameRows(picked, ["x#0", "a#0", "b#0", "c#0"])).toBe(false);
    expect(sameRows(picked, ["a#0", "c#0"])).toBe(false);
    expect(sameRows(picked, ["b#0", "a#0", "c#0"])).toBe(false);
    expect(sameRows(picked, ["a#0", "b#0", "d#0"])).toBe(false);
  });

  it("ends it when a copy of the dragged track is added ahead of it", () => {
    // The last row, the second copy of t, is picked up. Another device puts
    // a third copy at the head: the names of the copies shift, and "t#1" is
    // now the row that was first. Following the name would move that one.
    const picked = ["t#0", "u#0", "t#1"];
    const shown = ["t#0", "t#1", "u#0", "t#2"];
    expect(shown.indexOf("t#1")).toBe(1);
    expect(sameRows(picked, shown)).toBe(false);
  });
});

describe("landing", () => {
  const list = ["a", "b", "c", "d"];

  it("puts a row dragged up just before the row it is dropped on", () => {
    expect(landing(3, 1, false)).toBe(1);
    expect(moved(list, 3, 1)).toEqual(["a", "d", "b", "c"]);
  });

  it("puts a row dragged up just after the row it is dropped on", () => {
    expect(landing(3, 1, true)).toBe(2);
    expect(moved(list, 3, 2)).toEqual(["a", "b", "d", "c"]);
  });

  it("counts the place a row dragged down leaves behind it", () => {
    // Before "d": taking "a" out moves "d" up, so the place is one short.
    expect(landing(0, 3, false)).toBe(2);
    expect(moved(list, 0, 2)).toEqual(["b", "c", "a", "d"]);
    expect(landing(0, 3, true)).toBe(3);
    expect(moved(list, 0, 3)).toEqual(["b", "c", "d", "a"]);
  });

  it("asks for nothing when the row would stay where it is", () => {
    // On itself, either half, and on the near side of each neighbour.
    expect(landing(2, 2, false)).toBeNull();
    expect(landing(2, 2, true)).toBeNull();
    expect(landing(2, 1, true)).toBeNull();
    expect(landing(2, 3, false)).toBeNull();
  });

  it("lands every drop where the line was drawn", () => {
    for (let from = 0; from < list.length; from += 1) {
      for (let over = 0; over < list.length; over += 1) {
        for (const after of [false, true]) {
          const to = landing(from, over, after);
          const result = to === null ? list : moved(list, from, to);
          // The dragged row sits on the chosen side of the row dropped on,
          // unless that row is the dragged one.
          if (from === over) {
            expect(result).toEqual(list);
            continue;
          }
          const at = result.indexOf(list[from]);
          const target = result.indexOf(list[over]);
          expect(at - target).toBe(after ? 1 : -1);
        }
      }
    }
  });
});

describe("edgeScroll", () => {
  it("holds the page still in the middle of the window", () => {
    expect(edgeScroll(400, 800)).toBe(0);
    expect(edgeScroll(130, 800)).toBe(0);
    expect(edgeScroll(670, 800)).toBe(0);
  });

  it("scrolls up near the top and down near the bottom, faster further in", () => {
    expect(edgeScroll(60, 800)).toBeLessThan(0);
    expect(edgeScroll(10, 800)).toBeLessThan(edgeScroll(60, 800));
    expect(edgeScroll(790, 800)).toBeGreaterThan(edgeScroll(740, 800));
    expect(edgeScroll(-50, 800)).toBe(-14);
    expect(edgeScroll(900, 800)).toBe(14);
  });

  it("leaves a still middle in a short window", () => {
    expect(edgeScroll(150, 300)).toBe(0);
  });
});
