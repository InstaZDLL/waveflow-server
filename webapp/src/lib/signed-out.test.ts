import { afterEach, describe, expect, it, vi } from "vitest";

/** A fresh module each time: its in-memory flag is per document. */
async function fresh() {
  vi.resetModules();
  return import("./signed-out");
}

afterEach(() => {
  sessionStorage.clear();
});

describe("signedOutJustNow", () => {
  it("covers the landing after a sign-out in this document", async () => {
    const marker = await fresh();
    expect(marker.signedOutJustNow()).toBe(false);
    marker.markSignedOut();
    expect(marker.signedOutJustNow()).toBe(true);
  });

  it("crosses the provider's sign-out into the next document once", async () => {
    const leaving = await fresh();
    leaving.markSignedOut();
    leaving.markSignOutCrossing();

    // The page the provider returns to: a new document.
    const back = await fresh();
    expect(back.signedOutJustNow()).toBe(true);
    // Read twice in that document, as a double render does: still true.
    expect(back.signedOutJustNow()).toBe(true);

    // Any later document is a fresh visit.
    const later = await fresh();
    expect(later.signedOutJustNow()).toBe(false);
  });

  it("is taken by the landing in this document too", async () => {
    // The plain sign-out: the page is reached without leaving the document,
    // and a later document must not find the marker still there.
    const marker = await fresh();
    marker.markSignedOut();
    marker.markSignOutCrossing();
    expect(marker.signedOutJustNow()).toBe(true);
    const later = await fresh();
    expect(later.signedOutJustNow()).toBe(false);
  });

  it("ends with an explicit sign-in, the crossing marker included", async () => {
    const marker = await fresh();
    marker.markSignOutCrossing();
    marker.clearSignedOut();
    const next = await fresh();
    expect(next.signedOutJustNow()).toBe(false);
  });
});
