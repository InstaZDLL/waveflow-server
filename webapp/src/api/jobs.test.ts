import { afterEach, describe, expect, it, vi } from "vitest";

import {
  approveLibraryJob,
  grantLibraryWorker,
  listLibraryJobs,
  pastedRelease,
  putJobPolicies,
  retryJobPublication,
  searchCatalogueReleases,
} from "./index";

type Sent = { url: string; method: string; body: unknown };

/** Answers every request with `answer` and keeps what was sent. */
function stub(answer: unknown): Sent[] {
  const sent: Sent[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn((url: string, init?: RequestInit) => {
      sent.push({
        url,
        method: init?.method ?? "GET",
        body: typeof init?.body === "string" ? JSON.parse(init.body) : null,
      });
      return Promise.resolve(
        new Response(JSON.stringify(answer), { status: 200 }),
      );
    }),
  );
  return sent;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("a library's jobs", () => {
  it("asks for the page after a cursor, the first without one, or one state", async () => {
    const sent = stub({ jobs: [], next_cursor: null });

    await listLibraryJobs("lib 1");
    await listLibraryJobs("lib 1", { cursor: "1700000000000~abc" });
    await listLibraryJobs("lib 1", { state: "pending" });

    expect(sent[0]?.url).toBe("/api/v2/libraries/lib%201/jobs?limit=100");
    const second = new URLSearchParams(sent[1]?.url.split("?")[1]);
    expect(second.get("cursor")).toBe("1700000000000~abc");
    expect(second.get("state")).toBeNull();
    // One state only, for what must not be missed behind a hundred others.
    const third = new URLSearchParams(sent[2]?.url.split("?")[1]);
    expect(third.get("state")).toBe("pending");
  });

  it("names the edition only when one was chosen", async () => {
    const sent = stub({});

    await approveLibraryJob("lib", "job", "rel");
    await approveLibraryJob("lib", "job");

    expect(sent[0]?.url).toBe("/api/v2/libraries/lib/jobs/job/approve");
    expect(sent[0]?.body).toEqual({ release_mbid: "rel" });
    // A job whose request named its edition is approved as it stands.
    expect(sent[1]?.body).toEqual({});
  });

  it("sends a publication's retry with nothing to decode", async () => {
    const sent = stub({});

    await retryJobPublication("lib", "job");

    expect(sent[0]).toEqual({
      url: "/api/v2/libraries/lib/jobs/job/publication/retry",
      method: "POST",
      body: null,
    });
  });

  it("replaces a grant and the policies whole", async () => {
    const sent = stub([]);

    await grantLibraryWorker("lib", "worker", ["job:acquire.release"]);
    await putJobPolicies("lib", [{ kind: "acquire.release", policy: "auto" }]);
    // Built on a reading, a grant says what was read.
    await grantLibraryWorker("lib", "worker", [], ["job:acquire.release"]);

    expect(sent[0]).toEqual({
      url: "/api/v2/libraries/lib/workers/worker",
      method: "PUT",
      body: { capabilities: ["job:acquire.release"] },
    });
    expect(sent[1]?.body).toEqual({
      policies: [{ kind: "acquire.release", policy: "auto" }],
    });
    expect(sent[2]?.body).toEqual({
      capabilities: [],
      expected: ["job:acquire.release"],
    });
  });
});

describe("the catalogue search", () => {
  it("sends the artist and the group only when there is one", async () => {
    const sent = stub({ releases: [] });

    await searchCatalogueReleases({ title: "Homework" });
    await searchCatalogueReleases({
      title: "Homework",
      artist: "Daft Punk",
      releaseGroup: "group",
    });

    expect(sent[0]?.url).toBe("/api/v2/catalog-search/releases?q=Homework");
    const narrowed = new URLSearchParams(sent[1]?.url.split("?")[1]);
    expect(narrowed.get("artist")).toBe("Daft Punk");
    expect(narrowed.get("release_group")).toBe("group");
  });

  it("answers the releases, not their envelope", async () => {
    stub({ releases: [{ release_mbid: "rel" }] });

    expect(await searchCatalogueReleases({ title: "x" })).toEqual([
      { release_mbid: "rel" },
    ]);
  });
});

describe("a pasted release", () => {
  const id = "b84ee12a-09ef-421b-82de-0441a926375b";

  it("is read from a bare identifier or a release page", () => {
    expect(pastedRelease(`  ${id.toUpperCase()} `)).toBe(id);
    expect(pastedRelease(`https://musicbrainz.org/release/${id}`)).toBe(id);
    expect(
      pastedRelease(`https://beta.musicbrainz.org/release/${id}/cover-art`),
    ).toBe(id);
  });

  it("is not read from another kind of page, or another site", () => {
    // A release group's identifier would be sent as an edition and refused.
    expect(
      pastedRelease(`https://musicbrainz.org/release-group/${id}`),
    ).toBeNull();
    expect(pastedRelease(`https://example.org/release/${id}`)).toBeNull();
    expect(
      pastedRelease(`https://musicbrainz.org.example.org/release/${id}`),
    ).toBeNull();
    expect(pastedRelease("Homework")).toBeNull();
    expect(pastedRelease(`${id} and more`)).toBeNull();
  });
});
