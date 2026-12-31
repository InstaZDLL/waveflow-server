import { afterEach, describe, expect, it, vi } from "vitest";

import { getTracks } from "./index";

/** A server that knows every id but the ones named, and answers out of order. */
function serverWithout(...gone: string[]) {
  const asked: string[][] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (_url: string, init: RequestInit) => {
      const { tracks } = JSON.parse(String(init.body)) as { tracks: string[] };
      asked.push(tracks);
      return new Response(
        JSON.stringify({
          tracks: [...new Set(tracks)]
            .filter((id) => !gone.includes(id))
            .reverse()
            .map((id) => ({ id })),
          albums: [],
          artists: [],
        }),
      );
    }),
  );
  return asked;
}

afterEach(() => vi.unstubAllGlobals());

describe("getTracks", () => {
  it("asks in batches the server reads, and keeps the order asked", async () => {
    const asked = serverWithout();
    const ids = Array.from({ length: 1_201 }, (_, index) => `t${index}`);
    const songs = await getTracks(ids);
    expect(asked.map((batch) => batch.length)).toEqual([500, 500, 201]);
    expect(songs.map((song) => song.id)).toEqual(ids);
  });

  it("leaves out a track that is gone, and repeats one asked twice", async () => {
    serverWithout("b");
    const songs = await getTracks(["a", "b", "c", "a"]);
    expect(songs.map((song) => song.id)).toEqual(["a", "c", "a"]);
  });

  it("asks nothing for nothing, and passes a failure on", async () => {
    const asked = serverWithout();
    expect(await getTracks([])).toEqual([]);
    expect(asked).toEqual([]);
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => new Response("{}", { status: 503 })),
    );
    await expect(getTracks(["a"])).rejects.toThrow();
  });
});
