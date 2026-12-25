import { describe, expect, it } from "vitest";

import { landing } from "./row-reorder";

/** Moves `from` to `to` as the server does: taken out, then put back. */
function moved(list: string[], from: number, to: number): string[] {
  const next = [...list];
  const [entry] = next.splice(from, 1);
  next.splice(to, 0, entry);
  return next;
}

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
