import { describe, expect, it } from "vitest";

import type { TrackVersion } from "../../api";
import { versionFacts } from "./version-list";

/** `t` as the screen's would write the three units, in English. */
const t = ((key: string, values?: Record<string, unknown>) => {
  const unit = { "properties.khz": "kHz", "properties.bits": "bit" }[key];
  return `${values?.value} ${unit ?? "kbps"}`;
}) as Parameters<typeof versionFacts>[2];

const file = (more: Partial<TrackVersion>) =>
  ({
    codec: "FLAC",
    suffix: "flac",
    sample_rate: 44_100,
    bit_depth: 16,
    bitrate: 957,
    ...more,
  }) as TrackVersion;

describe("versionFacts", () => {
  it("names the container and each number with its unit", () => {
    expect(versionFacts(file({}), "en", t)).toBe(
      "FLAC · 44.1 kHz · 16 bit · 957 kbps",
    );
  });

  it("leaves out what the file does not report rather than writing zero", () => {
    expect(
      versionFacts(
        file({ codec: "MP3", bit_depth: null, sample_rate: null }),
        "en",
        t,
      ),
    ).toBe("MP3 · 957 kbps");
  });

  it("writes the sample rate in the reader's notation", () => {
    expect(versionFacts(file({ bitrate: null }), "fr", t)).toBe(
      "FLAC · 44,1 kHz · 16 bit",
    );
  });
});
