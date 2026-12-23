import { describe, expect, it } from "vitest";

import type { MusicBrainzArtist } from "../api";
import {
  artistFacts,
  artistPlace,
  lifeSpan,
  musicBrainzArtistPage,
} from "./musicbrainz-artist";

const nirvana: MusicBrainzArtist = {
  id: "5b11f4ce-a62d-471e-81fc-a69a8278c7da",
  name: "Nirvana",
  disambiguation: "90s US grunge band",
  kind: "Group",
  country: "US",
  area: "Aberdeen",
  begin_date: "1987",
  end_date: "1994-04-05",
  genres: ["Grunge"],
};

describe("what tells an artist from its namesakes", () => {
  it("reads the years off dates of any precision", () => {
    expect(lifeSpan(nirvana)).toBe("1987–1994");
    expect(
      lifeSpan({ ...nirvana, begin_date: "1987-01", end_date: null }),
    ).toBe("1987–");
  });

  it("says nothing of an end when the beginning is unknown", () => {
    expect(lifeSpan({ ...nirvana, begin_date: null })).toBeNull();
    expect(lifeSpan({ ...nirvana, begin_date: "" })).toBeNull();
  });

  it("prefers the area to the country, and a country to a continent", () => {
    expect(artistPlace(nirvana)).toBe("Aberdeen");
    expect(artistPlace({ ...nirvana, area: null })).toBe("US");
    expect(artistPlace({ ...nirvana, area: null, country: "XE" })).toBeNull();
    expect(artistPlace({ ...nirvana, area: null, country: "XK" })).toBe("XK");
  });

  it("lists what is known, and only that", () => {
    expect(artistFacts(nirvana)).toEqual([
      "90s US grunge band",
      "Group",
      "Aberdeen",
      "1987–1994",
    ]);
    expect(
      artistFacts({
        ...nirvana,
        disambiguation: null,
        kind: null,
        area: null,
        country: null,
        begin_date: null,
      }),
    ).toEqual([]);
  });

  it("links the artist's own page", () => {
    expect(musicBrainzArtistPage(nirvana.id)).toBe(
      "https://musicbrainz.org/artist/5b11f4ce-a62d-471e-81fc-a69a8278c7da",
    );
  });
});
