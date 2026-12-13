import { describe, expect, it } from "vitest";

import { translate } from "./index";

describe("translate", () => {
  // A value can be what somebody typed: a note, a search, a record's title.
  // It goes in as it is, and is not read as a replacement pattern.
  it("puts a value in as it is, dollars and all", () => {
    expect(
      translate("en", "requests.yourNote", { note: "Budget $$ edition $&" }),
    ).toBe("Your note: Budget $$ edition $&");
    expect(translate("en", "requests.dialogTitle", { title: "$1 & $'" })).toBe(
      "Ask for $1 & $'",
    );
  });
});
