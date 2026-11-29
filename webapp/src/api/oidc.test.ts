import { afterEach, describe, expect, it } from "vitest";

import { type KeptAttempt, takeOidcAttempt } from "./oidc";

afterEach(() => sessionStorage.clear());

function keep(state: string, attempt: KeptAttempt) {
  sessionStorage.setItem(`waveflow.oidc.${state}`, JSON.stringify(attempt));
}

describe("takeOidcAttempt", () => {
  /**
   * Two attempts in one tab — started, abandoned at the provider, started
   * again — are two entries. The first one's answer, however late, takes its
   * own and leaves the second's for when the provider sends it back.
   */
  it("takes the attempt for its state and leaves the others", () => {
    keep("first", { flow: "f1", binding: "b1", expires_at: 2_000 });
    keep("second", { flow: "f2", binding: "b2", expires_at: 3_000 });
    expect(takeOidcAttempt("first", 1_000)).toEqual({
      flow: "f1",
      binding: "b1",
      expires_at: 2_000,
    });
    expect(sessionStorage.getItem("waveflow.oidc.second")).not.toBeNull();
    expect(takeOidcAttempt("second", 1_000)?.flow).toBe("f2");
  });

  it("gives nothing for a state it does not hold, or holds no longer", () => {
    keep("once", { flow: "f", binding: "b", expires_at: 2_000 });
    expect(takeOidcAttempt("unknown", 1_000)).toBeNull();
    expect(takeOidcAttempt("once", 1_000)).not.toBeNull();
    // A reload of the return page finds nothing to present.
    expect(takeOidcAttempt("once", 1_000)).toBeNull();
  });

  /**
   * `expires_at` is on the server's clock. A browser running ahead of it must
   * not throw away an attempt the server would still accept: the server
   * decides, and refuses one that has really expired.
   */
  it("leaves whether an attempt is still valid to the server", () => {
    keep("late", { flow: "f", binding: "b", expires_at: 500 });
    expect(takeOidcAttempt("late", 1_000)?.flow).toBe("f");
  });

  it("drops only what is a day past its expiry, and leaves what is not its own", () => {
    const day = 24 * 60 * 60 * 1_000;
    keep("abandoned", { flow: "f", binding: "b", expires_at: 500 });
    keep("recent", { flow: "f", binding: "b", expires_at: 500 + day });
    keep("now", { flow: "f", binding: "b", expires_at: 5_000 + day });
    sessionStorage.setItem("waveflow.oidc.broken", "{not json");
    sessionStorage.setItem("waveflow.after-login", "/authorize?x=1");
    expect(takeOidcAttempt("now", 1_000 + day)).not.toBeNull();
    expect(sessionStorage.getItem("waveflow.oidc.abandoned")).toBeNull();
    expect(sessionStorage.getItem("waveflow.oidc.broken")).toBeNull();
    expect(sessionStorage.getItem("waveflow.oidc.recent")).not.toBeNull();
    expect(sessionStorage.getItem("waveflow.after-login")).toBe(
      "/authorize?x=1",
    );
  });
});
