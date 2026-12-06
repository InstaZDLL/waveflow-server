import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("./client", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./client")>();
  return {
    ...actual,
    request: vi.fn(),
    session: {
      access_token: "test-access",
      user: { id: "user-1", username: "warden", role: "admin" },
      device_id: "device-1",
    },
  };
});

import {
  acquisitionCoverUrl,
  approveAcquisitionRequest,
  getAcquisitionQuality,
  getAcquisitionRelease,
  getAcquisitionRequests,
  getAcquisitionStats,
  getMyAcquisitionRequests,
  refuseAcquisitionRequest,
  requestAcquisition,
  searchAcquisition,
  setAcquisitionQuality,
} from "./acquisition";
import { ApiError, request } from "./client";

const ask = vi.mocked(request);

beforeEach(() => {
  ask.mockReset();
});

afterEach(() => {
  vi.unstubAllGlobals();
});

const json = (body: unknown, status = 200) =>
  new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });

describe("searchAcquisition", () => {
  it("asks the sidecar for the encoded needle and returns its answer", async () => {
    const fetch = vi.fn().mockResolvedValue(
      json([
        {
          mbid: "release-1",
          title: "Post",
          artist: "Björk",
          year: 1995,
          kind: "Album",
        },
      ]),
    );
    vi.stubGlobal("fetch", fetch);

    const results = await searchAcquisition("björk post");

    expect(fetch).toHaveBeenCalledWith(
      "/acquire/search?q=bj%C3%B6rk%20post",
      expect.objectContaining({ signal: undefined }),
    );
    expect(results).toEqual([
      {
        mbid: "release-1",
        title: "Post",
        artist: "Björk",
        year: 1995,
        kind: "Album",
      },
    ]);
  });

  it("answers nothing the sidecar did not answer, never an error", async () => {
    const fetch = vi
      .fn()
      .mockResolvedValueOnce(new Response("no", { status: 502 }))
      .mockRejectedValueOnce(new Error("offline"));
    vi.stubGlobal("fetch", fetch);

    await expect(searchAcquisition("one")).resolves.toEqual([]);
    await expect(searchAcquisition("two")).resolves.toEqual([]);
  });
});

describe("requestAcquisition", () => {
  it("posts the release, the trimmed query, the quality and the signed-in user", async () => {
    ask.mockResolvedValue(json({ status: "pending" }));

    await expect(
      requestAcquisition(
        {
          mbid: "release-1",
          title: "Post",
          artist: "Björk",
          year: 1995,
          kind: "Album",
        },
        "  björk post  ",
        "opus-160",
      ),
    ).resolves.toBe("pending");

    expect(ask).toHaveBeenCalledWith("/acquire/request", {
      method: "POST",
      body: JSON.stringify({
        artist: "Björk",
        title: "Post",
        year: 1995,
        mbid: "release-1",
        user: "warden",
        query: "björk post",
        quality: "opus-160",
      }),
    });
  });

  it("sends no query or quality when none was chosen", async () => {
    ask.mockResolvedValue(json({ status: "acquired" }));

    await requestAcquisition({
      mbid: "release-1",
      title: "Post",
      artist: "Björk",
      year: null,
      kind: null,
    });

    const body = JSON.parse(ask.mock.calls[0][1]?.body as string);
    expect(body.query).toBeUndefined();
    expect(body.quality).toBeUndefined();
  });

  it("reports each status the sidecar can answer", async () => {
    for (const [answer, expected] of [
      ["acquired", "acquired"],
      ["acquiring", "acquiring"],
      ["pending", "pending"],
      ["notfound", "notfound"],
      ["something-new", "failed"],
    ] as const) {
      ask.mockResolvedValue(json({ status: answer }));
      await expect(
        requestAcquisition({
          mbid: "r",
          title: "t",
          artist: "a",
          year: null,
          kind: null,
        }),
      ).resolves.toBe(expected);
    }
  });

  it("distinguishes a refused session from a failed request", async () => {
    ask.mockRejectedValueOnce(new ApiError(401, "unauthorized"));
    ask.mockRejectedValueOnce(new ApiError(403, "forbidden"));
    ask.mockRejectedValueOnce(new Error("offline"));

    await expect(
      requestAcquisition({
        mbid: "r",
        title: "t",
        artist: "a",
        year: null,
        kind: null,
      }),
    ).resolves.toBe("unauthorized");
    await expect(
      requestAcquisition({
        mbid: "r",
        title: "t",
        artist: "a",
        year: null,
        kind: null,
      }),
    ).resolves.toBe("unauthorized");
    await expect(
      requestAcquisition({
        mbid: "r",
        title: "t",
        artist: "a",
        year: null,
        kind: null,
      }),
    ).resolves.toBe("failed");
  });
});

describe("release details", () => {
  it("returns the tracklist the sidecar sent", async () => {
    const fetch = vi.fn().mockResolvedValue(
      json({
        mbid: "release-1",
        title: "Post",
        artist: "Björk",
        year: 1995,
        kind: "Album",
        tracks: [{ position: 1, title: "Army of Me", length_ms: 228_000 }],
      }),
    );
    vi.stubGlobal("fetch", fetch);

    await expect(getAcquisitionRelease("release-1")).resolves.toEqual({
      mbid: "release-1",
      title: "Post",
      artist: "Björk",
      year: 1995,
      kind: "Album",
      tracks: [{ position: 1, title: "Army of Me", length_ms: 228_000 }],
    });
    expect(fetch).toHaveBeenCalledWith("/acquire/release?mbid=release-1");
  });

  it("gives no detail when the sidecar cannot answer", async () => {
    const fetch = vi
      .fn()
      .mockResolvedValueOnce(new Response("no", { status: 404 }))
      .mockRejectedValueOnce(new Error("offline"));
    vi.stubGlobal("fetch", fetch);

    await expect(getAcquisitionRelease("missing")).resolves.toBeNull();
    await expect(getAcquisitionRelease("offline")).resolves.toBeNull();
  });

  it("keeps the cover on this origin and encodes the id", () => {
    expect(acquisitionCoverUrl("a b/c")).toBe("/acquire/cover?mbid=a%20b%2Fc");
  });
});

describe("the admin dashboard", () => {
  it("asks for the chosen window and unwraps the history", async () => {
    ask.mockResolvedValue(json({ history: [{ t: 1, down_bps: 2 }] }));

    await expect(getAcquisitionStats("6h")).resolves.toEqual([
      { t: 1, down_bps: 2 },
    ]);
    expect(ask).toHaveBeenCalledWith("/acquire/admin/stats?range=6h");
  });

  it("answers no samples when the body carries none", async () => {
    ask.mockResolvedValue(json({}));
    await expect(getAcquisitionStats("5m")).resolves.toEqual([]);
  });

  it("lets a failed poll throw, so the curve keeps what it had", async () => {
    ask.mockRejectedValue(new Error("offline"));
    await expect(getAcquisitionStats("1h")).rejects.toThrow("offline");
  });

  it("reads and writes the acquisition quality", async () => {
    ask
      .mockResolvedValueOnce(
        json({
          declared: "opus-160",
          active: "opus-160",
          locked: true,
          profiles: ["source", "flac", "mp3-320", "opus-160"],
        }),
      )
      .mockResolvedValueOnce(new Response(null, { status: 204 }));

    await expect(getAcquisitionQuality()).resolves.toMatchObject({
      active: "opus-160",
      locked: true,
    });
    await expect(setAcquisitionQuality("flac")).resolves.toBe(true);
    expect(ask).toHaveBeenLastCalledWith("/acquire/admin/quality", {
      method: "POST",
      body: JSON.stringify({ quality: "flac" }),
    });
  });

  it("hides the panel's data when the sidecar cannot answer", async () => {
    ask.mockRejectedValueOnce(new Error("offline"));
    await expect(getAcquisitionQuality()).resolves.toBeNull();

    ask.mockRejectedValueOnce(new Error("offline"));
    await expect(setAcquisitionQuality("flac")).resolves.toBe(false);
  });

  it("lists the queue, and the caller's own requests only when named", async () => {
    ask.mockResolvedValueOnce(
      json({ requests: [{ id: "r1", status: "pending" }] }),
    );
    await expect(getAcquisitionRequests()).resolves.toEqual([
      { id: "r1", status: "pending" },
    ]);
    expect(ask).toHaveBeenCalledWith("/acquire/admin/requests");

    ask.mockClear();
    await expect(getMyAcquisitionRequests("")).resolves.toEqual([]);
    expect(ask).not.toHaveBeenCalled();

    ask.mockResolvedValueOnce(json({ requests: [] }));
    await expect(getMyAcquisitionRequests("warden")).resolves.toEqual([]);
    expect(ask).toHaveBeenCalledWith("/acquire/requests?user=warden");
  });

  it("approves for the status the sidecar answered, and refuses on success", async () => {
    ask
      .mockResolvedValueOnce(json({ status: "approved" }))
      .mockResolvedValueOnce(new Response(null, { status: 204 }))
      .mockRejectedValueOnce(new Error("offline"))
      .mockRejectedValueOnce(new Error("offline"));

    await expect(approveAcquisitionRequest("r 1")).resolves.toBe("approved");
    expect(ask).toHaveBeenNthCalledWith(
      1,
      "/acquire/admin/requests/r%201/approve",
      { method: "POST" },
    );
    await expect(refuseAcquisitionRequest("r 1")).resolves.toBe(true);
    expect(ask).toHaveBeenNthCalledWith(
      2,
      "/acquire/admin/requests/r%201/refuse",
      { method: "POST" },
    );

    await expect(approveAcquisitionRequest("missing")).resolves.toBeNull();
    await expect(refuseAcquisitionRequest("missing")).resolves.toBe(false);
  });
});
