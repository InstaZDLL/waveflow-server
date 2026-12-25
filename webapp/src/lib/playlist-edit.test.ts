import { QueryClient } from "@tanstack/react-query";
import { describe, expect, it } from "vitest";

import { keepEdited } from "./playlist-edit";

const key = ["playlists", "p"];

describe("keepEdited", () => {
  it("shows the edit's answer in place of what was held", () => {
    const client = new QueryClient();
    client.setQueryData(key, { songs: ["a", "b"] });
    expect(keepEdited(client, key, { songs: ["b", "a"] }, true)).toBe(true);
    expect(client.getQueryData(key)).toEqual({ songs: ["b", "a"] });
  });

  it("keeps nothing for an account that has signed out since", () => {
    // The next account's cache, holding its own view of a public playlist.
    const client = new QueryClient();
    client.setQueryData(key, { songs: ["theirs"] });
    expect(keepEdited(client, key, { songs: ["mine"] }, false)).toBe(false);
    expect(client.getQueryData(key)).toEqual({ songs: ["theirs"] });
  });

  it("does not bring back a playlist the cache has let go of", () => {
    const client = new QueryClient();
    expect(keepEdited(client, key, { songs: ["a"] }, true)).toBe(false);
    expect(client.getQueryData(key)).toBeUndefined();
    // Deleted while the edit was on its way.
    client.setQueryData(key, { songs: ["a"] });
    client.removeQueries({ queryKey: key, exact: true });
    expect(keepEdited(client, key, { songs: ["a"] }, true)).toBe(false);
    expect(client.getQueryData(key)).toBeUndefined();
  });
});
