import { describe, expect, it } from "vitest";

import type { CatalogueRelease, MemberRequest } from "../api";
import {
  indexedWords,
  mergedRequests,
  missingRecords,
  recordsOf,
  requestIsLive,
  requestsByRecord,
  sameRecord,
} from "./catalogue-records";

const post = { title: "Post", artist: "Björk" };

/**
 * The section under a search says "Not in your library", so a record the
 * library already holds must not appear there. The names come from tags and
 * from MusicBrainz, which spell case, accents, punctuation and joined credits
 * differently; these pin what counts as the same record and what does not.
 */
describe("sameRecord", () => {
  it("matches a title and artist that only differ in case and accents", () => {
    expect(sameRecord("post", "bjork", post)).toBe(true);
    expect(sameRecord("POST", "BJÖRK", post)).toBe(true);
  });

  it("ignores punctuation and spacing around a title", () => {
    expect(sameRecord("Post!", "Björk", post)).toBe(true);
    expect(sameRecord("  Post  ", "Björk", post)).toBe(true);
  });

  it("accepts a joined artist credit that contains the record's artist", () => {
    expect(sameRecord("Post", "Björk; Someone Else", post)).toBe(true);
    expect(sameRecord("Post", "Someone Else feat. Björk", post)).toBe(true);
  });

  it("refuses a different title, however close the artist is", () => {
    expect(sameRecord("Homogenic", "Björk", post)).toBe(false);
    expect(sameRecord("Post (Deluxe)", "Björk", post)).toBe(false);
  });

  it("refuses a different artist", () => {
    expect(sameRecord("Post", "Radiohead", post)).toBe(false);
  });

  it("does not find a short name inside a longer word", () => {
    const hits = { title: "Greatest Hits", artist: "Queen" };
    expect(sameRecord("Greatest Hits", "Queens of the Stone Age", hits)).toBe(
      false,
    );
    expect(
      sameRecord("Greatest Hits", "Madonna", { ...hits, artist: "M" }),
    ).toBe(false);
    expect(sameRecord("Greatest Hits", "Queen & David Bowie", hits)).toBe(true);
  });

  it("has nothing to match when either side is missing", () => {
    expect(sameRecord(null, "Björk", post)).toBe(false);
    expect(sameRecord("Post", undefined, post)).toBe(false);
    expect(sameRecord("Post", "Björk", { ...post, title: "" })).toBe(false);
  });

  it("tells two titles apart in a script that has no Latin letter", () => {
    const record = { title: "無罪モラトリアム", artist: "椎名林檎" };
    expect(sameRecord("無罪モラトリアム", "椎名林檎", record)).toBe(true);
    expect(sameRecord("勝訴ストリップ", "椎名林檎", record)).toBe(false);
    // A voicing mark is part of its syllable, not an accent to set aside.
    const papa = { title: "パパ", artist: "椎名林檎" };
    expect(sameRecord("パパ", "椎名林檎", papa)).toBe(true);
    expect(sameRecord("ババ", "椎名林檎", papa)).toBe(false);
    // Nor is the breve that makes one Cyrillic letter of another.
    const moy = { title: "Мой", artist: "Артист" };
    expect(sameRecord("Мой", "Артист", moy)).toBe(true);
    expect(sameRecord("Мои", "Артист", moy)).toBe(false);
  });
});

function release(
  mbid: string,
  group: string,
  over: Partial<CatalogueRelease["release_group"]> = {},
): CatalogueRelease {
  return {
    release_mbid: mbid,
    title: `Edition ${mbid}`,
    artist: "Björk",
    date: "1995-06-13",
    country: "GB",
    status: "Official",
    track_count: 11,
    release_group: {
      release_group_mbid: group,
      title: "Post",
      primary_type: "Album",
      secondary_types: [],
      first_release_date: "1995-06-13",
      ...over,
    },
  };
}

describe("recordsOf", () => {
  it("makes one record of the editions of one release group", () => {
    const records = recordsOf([
      release("a", "group-1"),
      release("b", "group-2", {
        title: "Telegram",
        secondary_types: ["Remix"],
      }),
      release("c", "group-1"),
    ]);
    expect(records).toEqual([
      {
        releaseGroup: "group-1",
        title: "Post",
        artist: "Björk",
        year: "1995",
        kinds: ["Album"],
      },
      {
        releaseGroup: "group-2",
        title: "Telegram",
        artist: "Björk",
        year: "1995",
        kinds: ["Album", "Remix"],
      },
    ]);
  });

  it("leaves out a record nobody is credited for", () => {
    const records = recordsOf([
      { ...release("a", "group-1"), artist: " " },
      release("b", "group-2"),
    ]);
    expect(records.map((record) => record.releaseGroup)).toEqual(["group-2"]);
  });

  it("falls back on the edition where the group says nothing", () => {
    const [record] = recordsOf([
      release("a", "group-1", {
        title: null,
        primary_type: null,
        first_release_date: null,
      }),
    ]);
    expect(record).toEqual({
      releaseGroup: "group-1",
      title: "Edition a",
      artist: "Björk",
      year: null,
      kinds: [],
    });
  });
});

describe("missingRecords", () => {
  const records = recordsOf([
    release("a", "group-1"),
    release("b", "group-2", { title: "Homogenic" }),
  ]);

  it("leaves out a record the library holds as an album", () => {
    const missing = missingRecords(records, {
      albums: [{ title: "post", artist: "Bjork" }],
      songs: [],
    });
    expect(missing.map((record) => record.title)).toEqual(["Homogenic"]);
  });

  it("leaves out a record a found track belongs to", () => {
    const missing = missingRecords(records, {
      albums: [],
      songs: [{ album: "Homogenic", artist: "Björk" }],
    });
    expect(missing.map((record) => record.title)).toEqual(["Post"]);
  });
});

function request(
  id: string,
  over: Partial<MemberRequest> & { state?: string } = {},
): MemberRequest {
  const { state = "pending", ...rest } = over;
  return {
    id,
    library_id: "library-1",
    kind: "acquire.release",
    release_group_mbid: "group-1",
    release_mbid: null,
    title: "Post",
    artist: "Björk",
    note: "",
    created_at: 1,
    withdrawn_at: null,
    job: {
      id: `${id}-job`,
      state,
      release_mbid: null,
      phase: null,
      error_code: null,
      delivery: null,
    },
    ...rest,
  };
}

/**
 * The library's search asks its index for every word it is sent, and the
 * index holds letters and digits only: a word of signs alone would have it
 * answer nothing.
 */
describe("indexedWords", () => {
  it("drops a word made of signs alone", () => {
    expect(indexedWords("Simon & Garfunkel")).toBe("Simon Garfunkel");
    expect(indexedWords("Sigur Rós ( )")).toBe("Sigur Rós");
    expect(indexedWords("  1999 -  Prince ")).toBe("1999 Prince");
  });

  it("keeps a word that holds a letter or a digit among signs", () => {
    expect(indexedWords("AC/DC P!nk +44")).toBe("AC/DC P!nk +44");
    expect(indexedWords("ビョーク 포스트")).toBe("ビョーク 포스트");
  });

  it("cuts a needle where the server would, before it drops a word", () => {
    const long = `${"a".repeat(254)} (Deluxe Edition)`;
    expect(indexedWords(long)).toBe("a".repeat(254));
  });

  it("is empty when no word is left", () => {
    expect(indexedWords("÷")).toBe("");
    expect(indexedWords(" & ")).toBe("");
  });
});

describe("requestsByRecord", () => {
  it("keeps the request under way over one that ended later", () => {
    const found = requestsByRecord(
      [
        request("refused", { state: "refused", created_at: 5 }),
        request("waiting", { created_at: 2 }),
      ],
      "library-1",
    );
    expect(found.get("group-1")?.id).toBe("waiting");
  });

  it("keeps the latest of the requests that ended", () => {
    const found = requestsByRecord(
      [
        request("first", { state: "refused", created_at: 1 }),
        request("second", { state: "not_found", created_at: 3 }),
      ],
      "library-1",
    );
    expect(found.get("group-1")?.id).toBe("second");
  });

  it("says nothing of a withdrawn request, nor of another library's", () => {
    const found = requestsByRecord(
      [
        request("withdrawn", { withdrawn_at: 9 }),
        request("elsewhere", { library_id: "library-2" }),
      ],
      "library-1",
    );
    expect(found.size).toBe(0);
  });
});

describe("mergedRequests", () => {
  it("keeps each request once, as the reading kept up to date has it", () => {
    const merged = mergedRequests(
      [request("old"), request("both", { state: "pending" })],
      [request("both", { state: "refused" }), request("new")],
    );
    expect(merged.map((read) => [read.id, read.job.state])).toEqual([
      ["old", "pending"],
      ["both", "refused"],
      ["new", "pending"],
    ]);
  });
});

describe("requestIsLive", () => {
  it("is over once the job ended or the request was withdrawn", () => {
    expect(requestIsLive(request("a"))).toBe(true);
    expect(requestIsLive(request("b", { state: "publishing" }))).toBe(true);
    expect(requestIsLive(request("c", { state: "succeeded" }))).toBe(false);
    expect(requestIsLive(request("d", { withdrawn_at: 4 }))).toBe(false);
    // A state this client does not know is a finished one.
    expect(requestIsLive(request("e", { state: "archived" }))).toBe(false);
  });
});
