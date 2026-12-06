import { describe, expect, it } from "vitest";

import { currentLyricLine, timedWords } from "./lyrics";

/**
 * The highlight in the now-playing view. Off-by-one here shows a line before
 * it is sung or holds the previous one through it, which is the whole of what
 * a synced sheet is for.
 */
describe("currentLyricLine", () => {
  const sheet = [
    { start: 0, value: "one" },
    { start: 5_000, value: "two" },
    { start: 12_500, value: "three" },
  ];

  it("holds a line until the next one starts", () => {
    expect(currentLyricLine(sheet, 0)).toBe(0);
    expect(currentLyricLine(sheet, 4.999)).toBe(0);
    expect(currentLyricLine(sheet, 5)).toBe(1);
    expect(currentLyricLine(sheet, 12.4)).toBe(1);
    expect(currentLyricLine(sheet, 12.5)).toBe(2);
    // Past the last start it stays on the last line rather than falling off.
    expect(currentLyricLine(sheet, 600)).toBe(2);
  });

  it("highlights nothing before the first line", () => {
    // A sheet whose first line starts late leaves an intro unhighlighted.
    const late = [{ start: 3_000, value: "late" }];
    expect(currentLyricLine(late, 0)).toBe(-1);
    expect(currentLyricLine(late, 2.9)).toBe(-1);
    expect(currentLyricLine(late, 3)).toBe(0);
  });

  it("highlights nothing in a sheet that carries no times", () => {
    // An unsynced sheet is a list of lines with no `start` at all. Every
    // position has to answer -1, or a plain lyric sheet would follow a
    // timeline it does not have.
    const plain = [{ value: "a" }, { value: "b" }];
    expect(currentLyricLine(plain, 0)).toBe(-1);
    expect(currentLyricLine(plain, 90)).toBe(-1);
  });

  it("stops at the first untimed line rather than skipping it", () => {
    // LRC files exist with a stray untimed line; treating it as "no start, keep
    // looking" would let a later line light up while this one is on screen.
    const mixed = [
      { start: 0, value: "a" },
      { value: "b" },
      { start: 9_000, value: "c" },
    ];
    expect(currentLyricLine(mixed, 30)).toBe(0);
  });

  it("has nothing to highlight in an empty sheet", () => {
    expect(currentLyricLine([], 10)).toBe(-1);
  });
});

/**
 * The word highlight inside the sung line. The server sends line starts, not
 * word cues, so the words are spread over the line's interval by their length.
 * This is an estimate; the tests pin the interval it must cover, not the exact
 * moment a particular syllable lights up.
 */
describe("timedWords", () => {
  it("fills the line from its start to the next line's, in order", () => {
    const words = timedWords(
      { start: 1_000, value: "one two three" },
      4_000,
      9_000,
    );

    expect(words.map((word) => word.value)).toEqual(["one", "two", "three"]);
    expect(words[0].start).toBe(1_000);
    expect(words.at(-1)?.end).toBe(4_000);
    // No gap and no overlap: each word starts exactly where the last ended.
    for (let index = 1; index < words.length; index += 1) {
      expect(words[index].start).toBeCloseTo(words[index - 1].end, 6);
    }
  });

  it("gives a longer word more of the line than a shorter one", () => {
    const words = timedWords({ start: 0, value: "a longword" }, 10_000, 20_000);
    const first = words[0].end - words[0].start;
    const second = words[1].end - words[1].start;
    expect(second).toBeGreaterThan(first);
  });

  it("closes the last line on the track when no next line follows", () => {
    const words = timedWords(
      { start: 2_000, value: "last line" },
      undefined,
      9_500,
    );
    expect(words.at(-1)?.end).toBe(9_500);
  });

  it("keeps a short line on screen for at least two seconds", () => {
    // A line followed by nothing, in a track whose duration says nothing
    // useful, still deserves long enough to be read.
    const words = timedWords({ start: 2_000, value: "last" }, undefined, 2_100);
    expect(words[0].end).toBe(4_000);
  });

  it("treats a next start that is not later as no next line", () => {
    const words = timedWords({ start: 5_000, value: "same" }, 5_000, 8_000);
    expect(words[0].end).toBe(8_000);
  });

  it("has nothing to time in an untimed or empty line", () => {
    expect(timedWords({ value: "plain" }, 3_000, 8_000)).toEqual([]);
    expect(timedWords({ start: 0, value: "   " }, 3_000, 8_000)).toEqual([]);
  });

  it("keeps punctuation with its word", () => {
    const words = timedWords({ start: 0, value: "wait, why?" }, 2_000, 8_000);
    expect(words.map((word) => word.value)).toEqual(["wait,", "why?"]);
  });
});
