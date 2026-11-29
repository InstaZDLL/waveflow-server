import { afterEach, describe, expect, it, vi } from "vitest";

import { readOwnSubsonicCredential, SUBSONIC_DISABLED } from "./index";

afterEach(() => {
  vi.unstubAllGlobals();
});

function answer(status: number, body: unknown) {
  vi.stubGlobal(
    "fetch",
    vi.fn().mockResolvedValue(
      new Response(JSON.stringify(body), {
        status,
        headers: { "content-type": "application/json" },
      }),
    ),
  );
}

describe("readOwnSubsonicCredential", () => {
  /**
   * A server with the Subsonic API turned off answers `409 subsonic_disabled`
   * (RFC-031 decision 8). The panel says so rather than an error: it is an
   * answer about the server, not a failure to get one.
   */
  it("reads a façade turned off as an answer", async () => {
    answer(409, {
      code: "subsonic_disabled",
      message: "The Subsonic API is turned off on this server",
    });
    await expect(readOwnSubsonicCredential()).resolves.toBe(SUBSONIC_DISABLED);
  });

  /** Another conflict is still a failure, and is not taken for the switch. */
  it("lets any other refusal through", async () => {
    answer(409, { code: "conflict", message: "conflict" });
    await expect(readOwnSubsonicCredential()).rejects.toMatchObject({
      status: 409,
      code: "conflict",
    });
  });

  it("still tells holding none from holding one", async () => {
    answer(200, null);
    await expect(readOwnSubsonicCredential()).resolves.toBeNull();
    answer(200, { created_at: 1, updated_at: 1 });
    await expect(readOwnSubsonicCredential()).resolves.toEqual({
      created_at: 1,
      updated_at: 1,
    });
  });
});
