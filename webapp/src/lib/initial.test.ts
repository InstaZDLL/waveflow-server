import { expect, it } from "vitest";

import { initial } from "./initial";

it("takes a whole character, whatever the script", () => {
  expect(initial("aurora")).toBe("A");
  expect(initial("  élan")).toBe("É");
  expect(initial("モーニング娘。")).toBe("モ");
  expect(initial("🎵 Emoji")).toBe("🎵");
  // Three people joined into one sign, a flag, and an accent set apart.
  const family = "\u{1F468}\u200D\u{1F469}\u200D\u{1F467}";
  expect(initial(`${family} Family`)).toBe(family);
  expect(initial("\u{1F1EB}\u{1F1F7} Radio")).toBe("\u{1F1EB}\u{1F1F7}");
  expect(initial("e\u0301lan")).toBe("E\u0301");
});

it("is empty for no name", () => {
  expect(initial("")).toBe("");
  expect(initial(undefined)).toBe("");
});
