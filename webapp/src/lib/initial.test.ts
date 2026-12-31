import { expect, it } from "vitest";

import { initial } from "./initial";

it("takes a whole character, whatever the script", () => {
  expect(initial("aurora")).toBe("A");
  expect(initial("  élan")).toBe("É");
  expect(initial("モーニング娘。")).toBe("モ");
  expect(initial("🎵 Emoji")).toBe("🎵");
});

it("is empty for no name", () => {
  expect(initial("")).toBe("");
  expect(initial(undefined)).toBe("");
});
