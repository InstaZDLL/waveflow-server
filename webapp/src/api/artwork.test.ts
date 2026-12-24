import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { artworkUrl, cachedArtworkUrl } from "./artwork";
import { artworkUrls, settledArtworkUrls } from "./client";
import { podcastShowArtworkId } from "./podcast-directory";

const DAY_MS = 24 * 60 * 60 * 1000;

describe("artworkUrl", () => {
  let asked: string[];
  let answers: number[];

  beforeEach(() => {
    asked = [];
    answers = [];
    artworkUrls.clear();
    settledArtworkUrls.clear();
    vi.useFakeTimers();
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: string | URL) => {
        asked.push(new URL(String(input), "http://server.test").pathname);
        const status = answers.shift() ?? 200;
        return new Response(status === 200 ? "bytes" : null, { status });
      }),
    );
    let made = 0;
    vi.spyOn(URL, "createObjectURL").mockImplementation(() => {
      made += 1;
      return `blob:${made}`;
    });
    vi.spyOn(URL, "revokeObjectURL").mockImplementation(() => {});
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("asks the artwork store for a content hash and the directory for a show", async () => {
    await artworkUrl("abc123");
    await artworkUrl(podcastShowArtworkId(42));
    expect(asked).toEqual([
      "/api/v2/artwork/abc123",
      "/api/v2/podcasts/directory/shows/42/artwork",
    ]);
  });

  it("remembers that a content hash is missing, and asks again for a show's picture", async () => {
    answers = [404, 404, 200];
    expect(await artworkUrl("abc123")).toBeNull();
    expect(await artworkUrl("abc123")).toBeNull();
    const show = podcastShowArtworkId(42);
    expect(await artworkUrl(show)).toBeNull();
    // The server holds a show's absence for a minute, then tries again.
    expect(await artworkUrl(show)).toBe("blob:1");
    expect(asked).toEqual([
      "/api/v2/artwork/abc123",
      "/api/v2/podcasts/directory/shows/42/artwork",
      "/api/v2/podcasts/directory/shows/42/artwork",
    ]);
  });

  it("holds a show's picture for a day, and a content hash's for the session", async () => {
    const show = podcastShowArtworkId(42);
    expect(await artworkUrl(show)).toBe("blob:1");
    expect(await artworkUrl("abc123")).toBe("blob:2");
    vi.advanceTimersByTime(DAY_MS - 1);
    expect(cachedArtworkUrl(show)).toBe("blob:1");
    expect(await artworkUrl(show)).toBe("blob:1");
    vi.advanceTimersByTime(1);
    // The show may name another picture by now: it is asked for again.
    expect(URL.revokeObjectURL).not.toHaveBeenCalled();
    expect(cachedArtworkUrl(show)).toBeNull();
    // And the bytes of the one it had are let go.
    expect(URL.revokeObjectURL).toHaveBeenCalledExactlyOnceWith("blob:1");
    expect(await artworkUrl(show)).toBe("blob:3");
    expect(cachedArtworkUrl("abc123")).toBe("blob:2");
    expect(await artworkUrl("abc123")).toBe("blob:2");
    expect(asked).toHaveLength(3);
  });
});
