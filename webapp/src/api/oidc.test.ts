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

  it("drops what has expired, and leaves what is not its own", () => {
    keep("stale", { flow: "f", binding: "b", expires_at: 500 });
    keep("live", { flow: "f", binding: "b", expires_at: 5_000 });
    sessionStorage.setItem("waveflow.after-login", "/authorize?x=1");
    expect(takeOidcAttempt("stale", 1_000)).toBeNull();
    expect(sessionStorage.getItem("waveflow.oidc.stale")).toBeNull();
    expect(sessionStorage.getItem("waveflow.oidc.live")).not.toBeNull();
    expect(sessionStorage.getItem("waveflow.after-login")).toBe(
      "/authorize?x=1",
    );
  });
});
