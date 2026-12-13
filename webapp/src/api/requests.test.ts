import { afterEach, describe, expect, it, vi } from "vitest";

import {
  getRequestCapabilities,
  listMyRequests,
  requestRecord,
  withdrawRequest,
} from "./index";

type Sent = { url: string; method: string; body: unknown };

/** Answers every request with `answer` and keeps what was sent. */
function stub(answer: unknown): Sent[] {
  const sent: Sent[] = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      sent.push({
        url: String(input),
        method: init?.method ?? "GET",
        body: init?.body ? JSON.parse(String(init.body)) : null,
      });
      return new Response(JSON.stringify(answer), {
        status: 200,
        headers: { "Content-Type": "application/json" },
      });
    }),
  );
  return sent;
}

afterEach(() => vi.unstubAllGlobals());

describe("a member's requests", () => {
  it("asks for a record by its release group, and never an edition", async () => {
    const sent = stub({});

    await requestRecord({
      libraryId: "lib",
      releaseGroup: "group-1",
      title: "Post",
      artist: "Björk",
      note: "the 1995 pressing",
    });

    expect(sent[0]).toEqual({
      url: "/api/v2/requests",
      method: "POST",
      body: {
        library_id: "lib",
        kind: "acquire.release",
        release_group_mbid: "group-1",
        title: "Post",
        artist: "Björk",
        note: "the 1995 pressing",
      },
    });
  });

  it("reads its own requests a page at a time, and what can be asked", async () => {
    const sent = stub({ requests: [], next_cursor: null, libraries: [] });

    await listMyRequests();
    await listMyRequests({ cursor: "next page" });
    await getRequestCapabilities();

    expect(sent.map((request) => request.url)).toEqual([
      "/api/v2/requests?limit=100",
      "/api/v2/requests?limit=100&cursor=next+page",
      "/api/v2/capabilities",
    ]);
  });

  it("withdraws a request by its identifier", async () => {
    const sent = stub(null);

    await withdrawRequest("request/1");

    expect(sent[0]).toMatchObject({
      url: "/api/v2/requests/request%2F1",
      method: "DELETE",
    });
  });
});
