import { afterEach, describe, expect, it } from "vitest";

import { type KeptAttempt, takeOidcAttempt } from "./oidc";

afterEach(() => sessionStorage.clear());

const DAY = 24 * 60 * 60 * 1_000;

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
    keep("first", { flow: "f1", binding: "b1", kept_at: 1_000 });
    keep("second", { flow: "f2", binding: "b2", kept_at: 2_000 });
    expect(takeOidcAttempt("first", 3_000)).toEqual({
      flow: "f1",
      binding: "b1",
      kept_at: 1_000,
    });
    expect(sessionStorage.getItem("waveflow.oidc.second")).not.toBeNull();
    expect(takeOidcAttempt("second", 3_000)?.flow).toBe("f2");
  });

  it("gives nothing for a state it does not hold, or holds no longer", () => {
    keep("once", { flow: "f", binding: "b", kept_at: 1_000 });
    expect(takeOidcAttempt("unknown", 2_000)).toBeNull();
    expect(takeOidcAttempt("once", 2_000)).not.toBeNull();
    // A reload of the return page finds nothing to present.
    expect(takeOidcAttempt("once", 2_000)).toBeNull();
  });

  /**
   * Whether an attempt is still valid is the server's to say, on its own
   * clock: the one the provider sent back is taken whatever this browser's
   * clock reads.
   */
  it("leaves whether an attempt is still valid to the server", () => {
    keep("late", { flow: "f", binding: "b", kept_at: 1_000 });
    expect(takeOidcAttempt("late", 1_000 + 2 * DAY)?.flow).toBe("f");
  });

  /**
   * The age of another attempt is read on this tab's clock alone: kept a
   * minute ago, it stays, however far this browser's clock is from the
   * server's.
   */
  it("drops only what this tab kept a day ago, and leaves what is not its own", () => {
    const now = 10 * DAY;
    keep("abandoned", { flow: "f", binding: "b", kept_at: now - DAY });
    keep("recent", { flow: "f", binding: "b", kept_at: now - 60_000 });
    keep("now", { flow: "f", binding: "b", kept_at: now });
    sessionStorage.setItem("waveflow.oidc.broken", "{not json");
    sessionStorage.setItem("waveflow.after-login", "/authorize?x=1");
    expect(takeOidcAttempt("now", now)).not.toBeNull();
    expect(sessionStorage.getItem("waveflow.oidc.abandoned")).toBeNull();
    expect(sessionStorage.getItem("waveflow.oidc.broken")).toBeNull();
    expect(sessionStorage.getItem("waveflow.oidc.recent")).not.toBeNull();
    expect(sessionStorage.getItem("waveflow.after-login")).toBe(
      "/authorize?x=1",
    );
  });
});
