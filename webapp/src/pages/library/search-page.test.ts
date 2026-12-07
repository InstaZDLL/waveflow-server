import { describe, expect, it } from "vitest";

import { sameRelease } from "./search-page";

const post = {
  mbid: "release-post",
  title: "Post",
  artist: "Björk",
  year: 1995,
  kind: "Album",
  cover_url:
    "/api/v2/acquisition/releases/release-post/cover?expires=1&signature=abc",
};

/**
 * The card under search says "Not in your library", so a release the library
 * already holds must not appear there. The names come from tags and from
 * MusicBrainz, which spell case, accents, punctuation and joined credits
 * differently; these pin what counts as the same release and what does not.
 */
describe("sameRelease", () => {
  it("matches a title and artist that only differ in case and accents", () => {
    expect(sameRelease("post", "bjork", post)).toBe(true);
    expect(sameRelease("POST", "BJÖRK", post)).toBe(true);
  });

  it("ignores punctuation and spacing around a title", () => {
    expect(sameRelease("Post!", "Björk", post)).toBe(true);
    expect(sameRelease("  Post  ", "Björk", post)).toBe(true);
  });

  it("accepts a joined artist credit that contains the release's artist", () => {
    expect(sameRelease("Post", "Björk; Someone Else", post)).toBe(true);
    expect(sameRelease("Post", "Someone Else feat. Björk", post)).toBe(true);
  });

  it("refuses a different title, however close the artist is", () => {
    expect(sameRelease("Homogenic", "Björk", post)).toBe(false);
    expect(sameRelease("Post (Deluxe)", "Björk", post)).toBe(false);
  });

  it("refuses a different artist", () => {
    expect(sameRelease("Post", "Radiohead", post)).toBe(false);
  });

  it("has nothing to match when either side is missing", () => {
    expect(sameRelease(null, "Björk", post)).toBe(false);
    expect(sameRelease("Post", undefined, post)).toBe(false);
    expect(sameRelease("Post", "Björk", { ...post, title: "" })).toBe(false);
  });
});
