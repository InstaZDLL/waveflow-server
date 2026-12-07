import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("./client", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./client")>();
  return { ...actual, request: vi.fn() };
});

import {
  acquisitionCoverUrl,
  approveAcquisitionRequest,
  cancelAcquisitionRequest,
  getAcquisitionQuality,
  getAcquisitionRelease,
  getAcquisitionRequests,
  getMyAcquisitionRequests,
  refuseAcquisitionRequest,
  requestAcquisition,
  searchAcquisition,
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

const release = {
  mbid: "599dffe0-62d3-44e2-a4bf-1171d6a9fa4e",
  title: "Post",
  artist: "Björk",
  year: 1995,
  kind: "Album",
  cover_url:
    "/api/v2/acquisition/releases/599dffe0-62d3-44e2-a4bf-1171d6a9fa4e/cover?expires=1&signature=abc",
};

const item = {
  id: "request-1",
  library_id: "library-1",
  library_name: "Music",
  requested_by: "listener",
  decided_by: null,
  release_group_mbid: release.mbid,
  artist: "Björk",
  title: "Post",
  year: 1995,
  requested_quality: "source",
  quality: null,
  status: "pending",
  error_code: null,
  error_detail: null,
  progress_bytes: null,
  total_bytes: null,
  scan_id: null,
  created_at: 1,
  updated_at: 1,
  decided_at: null,
  started_at: null,
  completed_at: null,
};

describe("searchAcquisition", () => {
  it("asks the server for the encoded needle and returns its answer", async () => {
    ask.mockResolvedValue(json([release]));

    await expect(searchAcquisition("björk post")).resolves.toEqual([release]);
    expect(ask).toHaveBeenCalledWith(
      "/api/v2/acquisition/search?q=bj%C3%B6rk%20post",
      expect.objectContaining({ signal: undefined }),
    );
  });

  it("answers nothing when the search is refused or unreachable", async () => {
    ask
      .mockResolvedValueOnce(new Response("no", { status: 502 }))
      .mockRejectedValueOnce(new Error("offline"));

    await expect(searchAcquisition("one")).resolves.toEqual([]);
    await expect(searchAcquisition("two")).resolves.toEqual([]);
  });
});

describe("requestAcquisition", () => {
  it("posts the library, release and chosen quality", async () => {
    ask.mockResolvedValue(json(item));

    await expect(
      requestAcquisition(release, "library-1", "opus-160"),
    ).resolves.toBe("pending");
    expect(ask).toHaveBeenCalledWith("/api/v2/acquisition/requests", {
      method: "POST",
      body: JSON.stringify({
        library_id: "library-1",
        mbid: release.mbid,
        requested_quality: "opus-160",
      }),
    });
  });

  it("omits a quality the caller did not choose", async () => {
    ask.mockResolvedValue(json(item));

    await requestAcquisition(release, "library-1");
    const body = JSON.parse(ask.mock.calls[0][1]?.body as string);
    expect(body.requested_quality).toBeUndefined();
  });

  it("maps every status the server can answer", async () => {
    for (const status of [
      "pending",
      "approved",
      "acquiring",
      "importing",
      "completed",
      "not_found",
      "failed",
      "refused",
      "cancelled",
    ] as const) {
      ask.mockResolvedValue(json({ ...item, status }));
      await expect(requestAcquisition(release, "library-1")).resolves.toBe(
        status,
      );
    }
  });

  it("distinguishes a refused session from a failed request", async () => {
    ask.mockResolvedValueOnce(new Response("no", { status: 401 }));
    ask.mockResolvedValueOnce(new Response("no", { status: 403 }));
    ask.mockRejectedValueOnce(new ApiError(401, "unauthorized"));

    await expect(requestAcquisition(release, "library-1")).resolves.toBe(
      "unauthorized",
    );
    await expect(requestAcquisition(release, "library-1")).resolves.toBe(
      "unauthorized",
    );
    await expect(requestAcquisition(release, "library-1")).resolves.toBe(
      "unauthorized",
    );
  });
});

describe("release details and cover", () => {
  it("returns the tracklist the server sent", async () => {
    ask.mockResolvedValue(
      json({
        mbid: release.mbid,
        title: "Post",
        artist: "Björk",
        year: 1995,
        kind: "Album",
        tracks: [{ position: 1, title: "Army of Me", length_ms: 228_000 }],
      }),
    );

    await expect(getAcquisitionRelease(release.mbid)).resolves.toMatchObject({
      mbid: release.mbid,
      tracks: [{ position: 1, title: "Army of Me" }],
    });
    expect(ask).toHaveBeenCalledWith(
      `/api/v2/acquisition/releases/${release.mbid}`,
    );
  });

  it("gives no detail when the server cannot answer", async () => {
    ask
      .mockResolvedValueOnce(new Response("no", { status: 404 }))
      .mockRejectedValueOnce(new Error("offline"));

    await expect(getAcquisitionRelease("missing")).resolves.toBeNull();
    await expect(getAcquisitionRelease("offline")).resolves.toBeNull();
  });

  it("keeps the signed cover on this origin", () => {
    expect(acquisitionCoverUrl(release.cover_url)).toBe(release.cover_url);
    expect(acquisitionCoverUrl("/api/v2/x/cover?expires=1&signature=abc")).toBe(
      "/api/v2/x/cover?expires=1&signature=abc",
    );
  });
});

describe("the queue", () => {
  it("reads the deployment's acquisition settings", async () => {
    ask.mockResolvedValue(
      json({
        default_quality: "source",
        quality_locked: false,
        enabled: true,
        profiles: ["source", "flac", "mp3-320", "opus-160"],
      }),
    );

    await expect(getAcquisitionQuality()).resolves.toMatchObject({
      default_quality: "source",
      enabled: true,
    });
    expect(ask).toHaveBeenCalledWith("/api/v2/acquisition/settings");
  });

  it("hides the settings when the server cannot answer", async () => {
    ask.mockRejectedValue(new Error("offline"));
    await expect(getAcquisitionQuality()).resolves.toBeNull();
  });

  it("passes filters as query parameters", async () => {
    ask.mockResolvedValue(json({ total: 1, requests: [item] }));

    await expect(
      getAcquisitionRequests({
        status: "pending",
        libraryId: "library-1",
        limit: 10,
        offset: 20,
      }),
    ).resolves.toEqual({ total: 1, requests: [item] });
    expect(ask).toHaveBeenCalledWith(
      "/api/v2/acquisition/requests?status=pending&library_id=library-1&limit=10&offset=20",
    );
  });

  it("reads this account's own requests with a limit", async () => {
    ask.mockResolvedValue(json({ total: 1, requests: [item] }));

    await expect(getMyAcquisitionRequests()).resolves.toEqual([item]);
    expect(ask).toHaveBeenCalledWith("/api/v2/acquisition/requests?limit=100");
  });

  it("approves with the chosen quality and refuses or cancels", async () => {
    ask
      .mockResolvedValueOnce(json({ ...item, status: "approved" }))
      .mockResolvedValueOnce(new Response(null, { status: 204 }))
      .mockResolvedValueOnce(new Response(null, { status: 204 }))
      .mockRejectedValueOnce(new Error("offline"));

    await expect(approveAcquisitionRequest("r 1", "flac")).resolves.toBe(
      "approved",
    );
    expect(ask).toHaveBeenNthCalledWith(
      1,
      "/api/v2/acquisition/requests/r%201/approve",
      { method: "POST", body: JSON.stringify({ quality: "flac" }) },
    );
    await expect(refuseAcquisitionRequest("r 1")).resolves.toBe(true);
    await expect(cancelAcquisitionRequest("r 1")).resolves.toBe(true);
    await expect(refuseAcquisitionRequest("missing")).resolves.toBe(false);
  });
});
