import { describe, expect, it } from "vitest";

import { directoryRefusal } from "./radio-directory";

describe("a directory station", () => {
  const station = (stream_url: string, hls = false) => ({ stream_url, hls });

  it("is offered where this browser can play it", () => {
    expect(
      directoryRefusal(station("https://radio.example.org/s"), "https:", false),
    ).toBeNull();
    // A clear-text stream is fine on a page served in clear text.
    expect(
      directoryRefusal(station("http://radio.example.org/s"), "http:", false),
    ).toBeNull();
    // And HLS where the browser plays it natively.
    expect(
      directoryRefusal(
        station("https://radio.example.org/s.m3u8", true),
        "https:",
        true,
      ),
    ).toBeNull();
  });

  it("is marked where it would fail, HLS first", () => {
    expect(
      directoryRefusal(
        station("https://radio.example.org/s.m3u8", true),
        "https:",
        false,
      ),
    ).toBe("hls");
    expect(
      directoryRefusal(station("http://radio.example.org/s"), "https:", false),
    ).toBe("mixed");
    expect(
      directoryRefusal(
        station("http://radio.example.org/s.m3u8", true),
        "https:",
        false,
      ),
    ).toBe("hls");
  });
});
