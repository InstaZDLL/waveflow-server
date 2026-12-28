import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  canvasUrl,
  currentUser,
  deniedRedirect,
  hasSession,
  isAllowedRedirect,
  listAlbums,
  listLibraries,
  login,
  logout,
  onSessionOwner,
  safeInternalPath,
  search,
} from "./index";

/**
 * Where the module sent the browser.
 *
 * A session that ends navigates to the sign-in screen, and jsdom implements no
 * navigation — left alone it prints "Not implemented" over the run. Only
 * `assign` is stood in for: `pathname` still reads the real location, because
 * the tests below drive it with `history.replaceState` and the module decides
 * whether to navigate by reading it.
 */
const realLocation = window.location;
let navigate: ReturnType<typeof vi.fn>;

beforeEach(() => {
  navigate = vi.fn();
  Object.defineProperty(window, "location", {
    configurable: true,
    value: {
      get pathname() {
        return realLocation.pathname;
      },
      assign: navigate,
    },
  });
});

afterEach(() => {
  Object.defineProperty(window, "location", {
    configurable: true,
    value: realLocation,
  });
  vi.unstubAllGlobals();
  // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
  document.cookie = "waveflow-csrf=; Max-Age=0; Path=/";
});

/**
 * These two guards are the client half of the OAuth redirect policy. Both were
 * added after review found the consent screen and the post-login hop navigating
 * to attacker-supplied targets, so they are covered here rather than left to
 * inspection.
 */
describe("isAllowedRedirect", () => {
  it("accepts what a native client can prove it controls", () => {
    expect(isAllowedRedirect("http://127.0.0.1:49152/cb")).toBe(true);
    expect(isAllowedRedirect("http://localhost:1234/cb")).toBe(true);
    expect(isAllowedRedirect("http://[::1]:5000/cb")).toBe(true);
    expect(isAllowedRedirect("https://desktop.example.com/cb")).toBe(true);
    expect(isAllowedRedirect("com.waveflow.desktop://auth")).toBe(true);
  });

  it("refuses targets that would carry the code elsewhere", () => {
    // Clear text to a remote host leaks the code off the machine.
    expect(isAllowedRedirect("http://evil.example.com/cb")).toBe(false);
    // A bare scheme is claimable by any other application.
    expect(isAllowedRedirect("waveflow://auth")).toBe(false);
    expect(isAllowedRedirect("javascript:alert(1)")).toBe(false);
    expect(isAllowedRedirect("not a url")).toBe(false);
    expect(isAllowedRedirect("")).toBe(false);
  });

  it("refuses a fragment, which the server also rejects", () => {
    expect(isAllowedRedirect("https://desktop.example.com/cb#frag")).toBe(
      false,
    );
  });
});

describe("a redirect target that names a response parameter", () => {
  it.each(["code", "state", "error", "error_description", "iss"])(
    "refuses %s",
    (name) => {
      expect(
        isAllowedRedirect(`http://127.0.0.1:49152/wf/callback?${name}=x`),
      ).toBe(false);
      expect(isAllowedRedirect(`app.waveflow:/connexion?a=1&${name}`)).toBe(
        false,
      );
    },
  );

  it("compares the name decoded, and leaves the client's own query alone", () => {
    expect(isAllowedRedirect("https://desktop.example.com/cb?%69ss=x")).toBe(
      false,
    );
    expect(isAllowedRedirect("http://127.0.0.1:49152/wf/callback")).toBe(true);
    expect(isAllowedRedirect("app.waveflow:/connexion")).toBe(true);
    expect(
      isAllowedRedirect("https://desktop.example.com/iss?flow=code&issuer=x"),
    ).toBe(true);
  });
});

describe("deniedRedirect", () => {
  it("names the error, the state and the issuer", () => {
    expect(
      deniedRedirect(
        "app.waveflow:/connexion",
        "the-state",
        "https://music.example.com:8443",
      ),
    ).toBe(
      "app.waveflow:/connexion?error=access_denied&state=the-state&iss=https%3A%2F%2Fmusic.example.com%3A8443",
    );
  });

  it("keeps the client's query and names no state it was not given", () => {
    const url = new URL(
      deniedRedirect(
        "http://127.0.0.1:49152/cb?flow=desktop",
        null,
        "http://192.168.1.10:4533",
      ),
    );
    expect([...url.searchParams]).toEqual([
      ["flow", "desktop"],
      ["error", "access_denied"],
      ["iss", "http://192.168.1.10:4533"],
    ]);
  });
});

describe("safeInternalPath", () => {
  it("keeps a same-document path", () => {
    expect(safeInternalPath("/albums")).toBe("/albums");
    expect(safeInternalPath("/authorize?client_id=x&state=y")).toBe(
      "/authorize?client_id=x&state=y",
    );
  });

  it("refuses anything that leaves the origin", () => {
    // Protocol-relative: location.assign would follow it to another host.
    expect(safeInternalPath("//evil.example.com")).toBeNull();
    // Browsers normalise backslashes, so this escapes just like "//".
    expect(safeInternalPath("/\\evil.example.com")).toBeNull();
    expect(safeInternalPath("https://evil.example.com")).toBeNull();
    expect(safeInternalPath("javascript:alert(1)")).toBeNull();
    expect(safeInternalPath("albums")).toBeNull();
    expect(safeInternalPath(null)).toBeNull();
    expect(safeInternalPath("")).toBeNull();
  });

  it("refuses a control character wherever it stands", () => {
    // The URL parser strips tabs and line breaks, so each of these resolves
    // to "//evil.example" and leaves the origin.
    expect(safeInternalPath("/\t/evil.example")).toBeNull();
    expect(safeInternalPath("/\n/evil.example")).toBeNull();
    expect(safeInternalPath("/\r/evil.example")).toBeNull();
    // Anywhere in the value, at either end of the range.
    expect(safeInternalPath("/albums\u0000")).toBeNull();
    expect(safeInternalPath("/albums?q=a\u001fb")).toBeNull();
    expect(safeInternalPath("/albums\u007f")).toBeNull();
    // The neighbours of the range are ordinary characters.
    expect(safeInternalPath("/albums/a b")).toBe("/albums/a b");
    expect(safeInternalPath("/albums/~")).toBe("/albums/~");
  });
});

describe("session refresh failures", () => {
  const webSession = {
    access_token: "test-access",
    user: { id: "user-id", username: "listener", role: "user" },
    device_id: "device-id",
  };

  async function establishSession(refreshResult: () => Promise<Response>) {
    window.history.replaceState(null, "", "/login");
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    vi.stubGlobal(
      "fetch",
      vi
        .fn()
        .mockResolvedValueOnce(
          new Response(JSON.stringify(webSession), { status: 200 }),
        )
        .mockResolvedValueOnce(new Response(null, { status: 401 }))
        .mockImplementationOnce(refreshResult),
    );
    await login("listener", "password");
    expect(hasSession()).toBe(true);
  }

  it("clears an established session when refresh loses the network", async () => {
    await establishSession(() =>
      Promise.reject(new TypeError("network unavailable")),
    );

    await expect(listLibraries()).rejects.toMatchObject({ status: 401 });
    expect(hasSession()).toBe(false);
  });

  /**
   * A renewal takes a round trip, and a sign-out during that round trip used to
   * be undone by it: `logout` cleared the session, the answer arrived
   * afterwards, and the assignment put the previous account's token straight
   * back. The visitor was on the sign-in screen and still authenticated.
   *
   * Asserted on `hasSession` and not on the rejection: the call fails either
   * way — the retry meets the same 401 — and only the session says whether the
   * sign-out took.
   */
  it("lets a sign-out stand even when a renewal was already in flight", async () => {
    window.history.replaceState(null, "", "/");
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    let answerRefresh = () => {};
    const heldRefresh = new Promise<Response>((resolve) => {
      answerRefresh = () =>
        resolve(new Response(JSON.stringify(webSession), { status: 200 }));
    });
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = String(input);
        if (url.endsWith("/web/auth/login")) {
          return Promise.resolve(
            new Response(JSON.stringify(webSession), { status: 200 }),
          );
        }
        // Held, so the sign-out below happens while it is still out.
        if (url.endsWith("/web/auth/refresh")) return heldRefresh;
        if (url.endsWith("/web/auth/logout")) {
          return Promise.resolve(new Response(null, { status: 204 }));
        }
        return Promise.resolve(new Response(null, { status: 401 }));
      }),
    );

    await login("listener", "password");
    expect(hasSession()).toBe(true);

    const meetingA401 = listLibraries();
    await logout();
    expect(hasSession()).toBe(false);

    answerRefresh();
    await expect(meetingA401).rejects.toMatchObject({ status: 401 });
    // The renewal answered for an account that had already left.
    expect(hasSession()).toBe(false);
  });

  /**
   * The renewal in flight is shared between callers so a rotating token is not
   * spent twice — but only between callers of the same session. One that
   * outlived the account it was started for answers `false` on purpose, and
   * handing that answer to somebody who asked after a new session began would
   * fail their request for a reason that had stopped applying.
   */
  it("does not hand a renewal from a session that ended to the next one", async () => {
    window.history.replaceState(null, "", "/");
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    let renewals = 0;
    let answerFirst = () => {};
    const heldRefresh = new Promise<Response>((resolve) => {
      answerFirst = () =>
        resolve(new Response(JSON.stringify(webSession), { status: 200 }));
    });
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = String(input);
        if (url.endsWith("/web/auth/login")) {
          return Promise.resolve(
            new Response(JSON.stringify(webSession), { status: 200 }),
          );
        }
        if (url.endsWith("/web/auth/refresh")) {
          renewals += 1;
          // The first is held; anything after it answers at once.
          return renewals === 1
            ? heldRefresh
            : Promise.resolve(
                new Response(JSON.stringify(webSession), { status: 200 }),
              );
        }
        if (url.endsWith("/web/auth/logout")) {
          return Promise.resolve(new Response(null, { status: 204 }));
        }
        return Promise.resolve(new Response(null, { status: 401 }));
      }),
    );

    await login("listener", "password");
    const duringFirstSession = listLibraries();
    // Waited for rather than assumed: the 401 and the renewal it starts are a
    // few microtasks away from the call itself.
    await vi.waitFor(() => expect(renewals).toBe(1));

    await logout();
    // A caller after the session changed must not be given the renewal that is
    // still out for the one that left.
    const afterItEnded = listLibraries();
    await expect(afterItEnded).rejects.toMatchObject({ status: 401 });
    expect(renewals).toBe(2);

    answerFirst();
    await expect(duringFirstSession).rejects.toMatchObject({ status: 401 });
  });

  it("clears an established session when refresh JSON is malformed", async () => {
    await establishSession(() =>
      Promise.resolve(new Response("not-json", { status: 200 })),
    );

    await expect(listLibraries()).rejects.toMatchObject({ status: 401 });
    expect(hasSession()).toBe(false);
  });
});

/**
 * `collect` grew a parameter bag so the albums page could ask the server for an
 * order instead of sorting a page of the catalogue in the browser. Paging is
 * the part worth pinning: the order has to travel on *every* request, not only
 * the first, or the second page comes back sorted differently from the first.
 */
describe("listAlbums", () => {
  const album = (id: number) => ({ id: `album-${id}`, title: `Album ${id}` });

  /** Answers `pages` in turn and records every URL it was asked for. */
  function stubPages(pages: unknown[][]) {
    const urls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) => {
        urls.push(url);
        const page = pages[urls.length - 1] ?? [];
        return Promise.resolve(
          new Response(JSON.stringify(page), { status: 200 }),
        );
      }),
    );
    return urls;
  }

  it("carries the order onto every page, not just the first", async () => {
    const full = Array.from({ length: 500 }, (_, index) => album(index));
    const urls = stubPages([full, [album(500)]]);

    const albums = await listAlbums("newest");

    expect(urls).toHaveLength(2);
    for (const url of urls) {
      expect(new URLSearchParams(url.split("?")[1]).get("sort")).toBe("newest");
    }
    expect(albums).toHaveLength(501);
    // Order survives the concatenation: the server sorted, the client appended.
    expect(albums[0]?.id).toBe("album-0");
    expect(albums[500]?.id).toBe("album-500");
  });

  it("offsets each page by the page size", async () => {
    const full = Array.from({ length: 500 }, (_, index) => album(index));
    const urls = stubPages([full, []]);

    await listAlbums("newest");

    const offsets = urls.map((url) =>
      new URLSearchParams(url.split("?")[1]).get("offset"),
    );
    expect(offsets).toEqual(["0", "500"]);
  });

  it("sends no order when none is chosen, leaving the server default", async () => {
    const urls = stubPages([[album(1)]]);

    await listAlbums();

    expect(urls).toHaveLength(1);
    expect(new URLSearchParams(urls[0]?.split("?")[1]).has("sort")).toBe(false);
  });
});

/**
 * Search became scopeable on 2026-09-14, and the screen stopped warning that
 * it was not. Whether the scope actually travels is the whole of that change
 * from here: a client that dropped `library_id` would show the same reassuring
 * sentence over results from every library.
 */
describe("search", () => {
  function stubOnce() {
    const urls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) => {
        urls.push(url);
        return Promise.resolve(
          new Response(JSON.stringify({ artists: [], albums: [], songs: [] }), {
            status: 200,
          }),
        );
      }),
    );
    return urls;
  }

  it("carries the active library", async () => {
    const urls = stubOnce();

    await search("beacon", "lib-1");

    const query = new URLSearchParams(urls[0]?.split("?")[1]);
    expect(query.get("q")).toBe("beacon");
    expect(query.get("library_id")).toBe("lib-1");
  });

  it("sends none when the account is not scoped to one", async () => {
    // An account with no library, or a listing that could not be read: the
    // route treats an absent `library_id` as every library it may see, so
    // sending an empty one would be asking for a library named "".
    const urls = stubOnce();

    await search("beacon");

    const query = new URLSearchParams(urls[0]?.split("?")[1]);
    expect(query.get("q")).toBe("beacon");
    expect(query.has("library_id")).toBe(false);
  });

  it("escapes a query the URL would otherwise read as structure", async () => {
    const urls = stubOnce();

    await search("rock & roll?a=b", "lib-1");

    const query = new URLSearchParams(urls[0]?.split("?")[1]);
    expect(query.get("q")).toBe("rock & roll?a=b");
    expect(query.get("library_id")).toBe("lib-1");
  });
});

/**
 * The ticket is how the web client asks whether a track has a canvas, so its
 * two answers have to stay apart. A 404 is the server saying there is none;
 * anything else is the server not answering, and reading that as none would
 * quietly stop offering the removal of a loop that is still there.
 */
describe("canvasUrl", () => {
  /** Answers every request with `response`, recording the URLs asked for. */
  function answer(response: Response) {
    const urls: string[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((url: string) => {
        urls.push(url);
        return Promise.resolve(response);
      }),
    );
    return urls;
  }

  // A track per case, deliberately. What the module remembers about a track
  // outlives a test here — this file imports it once rather than reloading it —
  // and a 404 is now remembered, so sharing an identifier would make each of
  // these depend on the ones before it. What that memory does is covered in
  // `session.test.ts`, where a fresh module per test can show it.

  it("mints a ticket for the track and hands back its URL", async () => {
    const urls = answer(
      new Response(
        JSON.stringify({ url: "/api/v2/canvas-stream/sealed", expires_at: 42 }),
        { status: 200 },
      ),
    );

    await expect(canvasUrl("has-one")).resolves.toEqual({
      url: "/api/v2/canvas-stream/sealed",
      expiresAt: 42,
    });
    expect(urls).toEqual(["/api/v2/tracks/has-one/canvas-ticket"]);
  });

  it("reads a 404 as a track without a canvas", async () => {
    answer(new Response(null, { status: 404 }));

    await expect(canvasUrl("has-none")).resolves.toBeNull();
  });

  it("throws a failure rather than calling it no canvas", async () => {
    answer(new Response(null, { status: 503 }));

    await expect(canvasUrl("unanswerable")).rejects.toMatchObject({
      status: 503,
    });
  });
});

describe("logout", () => {
  // What the offline copies hear: the account a session opens for, and
  // `null` once a sign-out is confirmed. A listener cannot be taken back, so
  // one is set for the whole file and its record emptied before each test.
  const owners: Array<string | null> = [];
  onSessionOwner((userId) => {
    owners.push(userId);
  });
  beforeEach(() => {
    owners.length = 0;
  });

  function answering(response: Response) {
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(response));
  }

  it("hands back the provider's sign-out address when the server names one", async () => {
    const address = "https://idp.example.org/end-session?client_id=waveflow";
    answering(
      new Response(JSON.stringify({ end_session_url: address }), {
        status: 200,
      }),
    );
    await expect(logout()).resolves.toBe(address);
    expect(hasSession()).toBe(false);
  });

  it("keeps a background 401 from reloading the page while it signs out", async () => {
    // RFC-031 decision 13: the server revokes the session before it answers,
    // so a request in flight can meet a 401 in between. Reloading `/login`
    // then would abandon the provider's sign-out.
    window.history.replaceState(null, "", "/");
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    const address = "https://idp.example.org/end-session?client_id=waveflow";
    let answerLogout = () => {};
    const heldLogout = new Promise<Response>((resolve) => {
      answerLogout = () =>
        resolve(
          new Response(JSON.stringify({ end_session_url: address }), {
            status: 200,
          }),
        );
    });
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL) => {
        const url = String(input);
        if (url.endsWith("/web/auth/login")) {
          return Promise.resolve(
            new Response(
              JSON.stringify({
                access_token: "test-access",
                user: { id: "user-id", username: "listener", role: "user" },
                device_id: "device-id",
              }),
              { status: 200 },
            ),
          );
        }
        if (url.endsWith("/web/auth/logout")) return heldLogout;
        // The revoked session: every other request, the renewal included.
        return Promise.resolve(new Response(null, { status: 401 }));
      }),
    );
    await login("listener", "password");

    const signingOut = logout();
    await expect(listLibraries()).rejects.toMatchObject({ status: 401 });
    expect(navigate).not.toHaveBeenCalled();

    answerLogout();
    await expect(signingOut).resolves.toBe(address);
    expect(navigate).not.toHaveBeenCalled();
  });

  it("answers null for a plain sign-out", async () => {
    answering(new Response(null, { status: 204 }));
    await expect(logout()).resolves.toBeNull();
  });

  const held = {
    access_token: "test-access",
    user: { id: "user-id", username: "listener", role: "user" },
    device_id: "device-id",
  };

  /**
   * A session to sign out of, what each sign-out is answered in turn, and
   * whom the browser's cookie signs in when it is asked afterwards: a
   * session, or `null` for nobody.
   */
  function signedIn(
    answers: Array<() => Response>,
    cookie: typeof held | null = null,
  ) {
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    const sent: Headers[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith("/web/auth/login")) {
          return Promise.resolve(
            new Response(JSON.stringify(held), { status: 200 }),
          );
        }
        if (url.endsWith("/web/auth/logout")) {
          sent.push(new Headers(init?.headers));
          const answer = answers[Math.min(sent.length, answers.length) - 1];
          return Promise.resolve(answer?.() ?? new Response(null));
        }
        if (url.endsWith("/web/auth/refresh")) {
          return Promise.resolve(
            cookie
              ? new Response(JSON.stringify(cookie), { status: 200 })
              : new Response(null, { status: 401 }),
          );
        }
        return Promise.resolve(new Response(null, { status: 401 }));
      }),
    );
    return sent;
  }
  const answer = (status: number) => () => new Response(null, { status });

  it("names the account whose session it means to end", async () => {
    // The browser's cookie is every tab's: the server ends the session of
    // the account named here, or nothing.
    const sent = signedIn([answer(204)]);
    await login("listener", "password");
    await logout();
    expect(sent).toHaveLength(1);
    expect(sent[0]?.get("x-waveflow-account")).toBe("user-id");
    // The account's offline copies leave with it, once the server said so.
    expect(owners).toEqual(["user-id", null]);
  });

  it("keeps the session when the server could not end it", async () => {
    // A sign-out nobody heard is not one: the cookie is still good, and a
    // document that forgot its session would only hide it.
    signedIn([answer(503)], held);
    await login("listener", "password");
    await expect(logout()).rejects.toMatchObject({ status: 503 });
    expect(hasSession()).toBe(true);
    // Nor are its offline copies given up for a sign-out that did not happen.
    expect(owners).toEqual(["user-id"]);
  });

  it("keeps the session when the request never left", async () => {
    signedIn([
      () => {
        throw new TypeError("network unavailable");
      },
    ]);
    await login("listener", "password");
    await expect(logout()).rejects.toBeInstanceOf(TypeError);
    expect(hasSession()).toBe(true);
  });

  it("takes a refusal for the sign-out when the cookie opens nothing", async () => {
    // Signed out from another tab, or ended on the server: the refusal is
    // of a session that is over, and asking again would be refused for ever.
    for (const status of [401, 403, 409]) {
      const sent = signedIn([answer(status)], null);
      await login("listener", "password");
      await expect(logout(), String(status)).resolves.toBeNull();
      expect(hasSession(), String(status)).toBe(false);
      expect(sent, String(status)).toHaveLength(1);
    }
    // Signing out is not an expiry: nobody is sent anywhere by it.
    expect(navigate).not.toHaveBeenCalled();
  });

  it("asks once more when a renewal had crossed the sign-out", async () => {
    // The cookie is still this account's: the token it left with had been
    // rotated on the way. With the renewed one the server hears it.
    const sent = signedIn([answer(409), answer(204)], held);
    await login("listener", "password");
    await expect(logout()).resolves.toBeNull();
    expect(sent).toHaveLength(2);
    expect(hasSession()).toBe(false);
  });

  it("waits for a renewal already out before asking whom the cookie signs in", async () => {
    // The renewal has retired the token while its answer is on the way: a
    // second one sent meanwhile would be refused, and read as nobody being
    // signed in, with a live session left behind a sign-in page.
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    let release = () => {};
    const firstAnswer = new Promise<void>((resolve) => {
      release = resolve;
    });
    let renewals = 0;
    let out = 0;
    let most = 0;
    let reads = 0;
    const signOuts: number[] = [];
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        if (url.endsWith("/web/auth/login")) {
          return new Response(JSON.stringify(held), { status: 200 });
        }
        if (url.endsWith("/web/auth/refresh")) {
          renewals += 1;
          out += 1;
          most = Math.max(most, out);
          if (renewals === 1) await firstAnswer;
          out -= 1;
          return new Response(JSON.stringify(held), { status: 200 });
        }
        if (url.endsWith("/web/auth/logout")) {
          signOuts.push(renewals);
          return new Response(null, {
            status: signOuts.length === 1 ? 409 : 204,
          });
        }
        // A read in the background: refused once, which starts the renewal.
        reads += 1;
        return reads === 1
          ? new Response(null, { status: 401 })
          : new Response("[]", { status: 200 });
      }),
    );
    await login("listener", "password");
    const reading = listLibraries();
    await vi.waitFor(() => expect(renewals).toBe(1));

    const leaving = logout();
    await vi.waitFor(() => expect(signOuts).toHaveLength(1));
    // Refused, and nothing asked of the cookie while the renewal is out.
    expect(renewals).toBe(1);

    release();
    await expect(leaving).resolves.toBeNull();
    expect(most).toBe(1);
    expect(renewals).toBe(2);
    expect(signOuts).toHaveLength(2);
    expect(hasSession()).toBe(false);
    await reading.catch(() => undefined);
  });

  it("leaves alone a session signed in while it asked whom the cookie signs in", async () => {
    // The answer comes back for the account that was leaving, after another
    // has signed in here: put in place, it would undo that sign-in.
    const other = {
      ...held,
      user: { id: "other-id", username: "other", role: "user" },
    };
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    let answer = () => {};
    const heldAnswer = new Promise<void>((resolve) => {
      answer = resolve;
    });
    let signIns = 0;
    let asked = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        if (url.endsWith("/web/auth/login")) {
          signIns += 1;
          return new Response(JSON.stringify(signIns === 1 ? held : other), {
            status: 200,
          });
        }
        if (url.endsWith("/web/auth/refresh")) {
          asked += 1;
          await heldAnswer;
          return new Response(JSON.stringify(held), { status: 200 });
        }
        if (url.endsWith("/web/auth/logout")) {
          return new Response(null, { status: 409 });
        }
        return new Response("[]", { status: 200 });
      }),
    );
    await login("listener", "password");
    const leaving = logout();
    await vi.waitFor(() => expect(asked).toBe(1));
    await login("other", "password");

    answer();
    await expect(leaving).rejects.toMatchObject({ status: 409 });
    // Not known whose cookie it is, so not the refusal of another account.
    await expect(leaving).rejects.not.toMatchObject({
      code: "session_changed",
    });
    expect(currentUser()?.id).toBe("other-id");
  });

  it("tells its caller when somebody signed in while the server was answering", async () => {
    // The sign-out went through, of the account that was leaving: the one
    // signed in since is kept, and nobody is sent to a sign-in page for it.
    const other = {
      ...held,
      user: { id: "other-id", username: "other", role: "user" },
    };
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    let answer = () => {};
    const heldAnswer = new Promise<void>((resolve) => {
      answer = resolve;
    });
    let signIns = 0;
    let asked = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        if (url.endsWith("/web/auth/login")) {
          signIns += 1;
          return new Response(JSON.stringify(signIns === 1 ? held : other), {
            status: 200,
          });
        }
        if (url.endsWith("/web/auth/logout")) {
          asked += 1;
          await heldAnswer;
          return new Response(null, { status: 204 });
        }
        return new Response("[]", { status: 200 });
      }),
    );
    await login("listener", "password");
    const leaving = logout();
    await vi.waitFor(() => expect(asked).toBe(1));
    await login("other", "password");

    answer();
    await expect(leaving).rejects.toMatchObject({ code: "session_changed" });
    expect(currentUser()?.id).toBe("other-id");
  });

  it("finishes the sign-out of a session it had to put back to ask again", async () => {
    // A read in the background finds the session over first and ends it
    // here, which moves the generation; asked whom the cookie signs in, the
    // sign-out puts the same account's session back and is then heard. That
    // session is not somebody else's sign-in: it is the one just ended.
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    let refuse = () => {};
    const heldRefusal = new Promise<void>((resolve) => {
      refuse = resolve;
    });
    let signOuts = 0;
    let renewals = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL) => {
        const url = String(input);
        if (url.endsWith("/web/auth/login")) {
          return new Response(JSON.stringify(held), { status: 200 });
        }
        if (url.endsWith("/web/auth/logout")) {
          signOuts += 1;
          if (signOuts === 1) await heldRefusal;
          return new Response(null, { status: signOuts === 1 ? 409 : 204 });
        }
        if (url.endsWith("/web/auth/refresh")) {
          renewals += 1;
          // The read's renewal meets a token just rotated; the sign-out's
          // asking, the cookie the rotation left.
          return renewals === 1
            ? new Response(null, { status: 401 })
            : new Response(JSON.stringify(held), { status: 200 });
        }
        return new Response(null, { status: 401 });
      }),
    );
    await login("listener", "password");
    const leaving = logout();
    await vi.waitFor(() => expect(signOuts).toBe(1));
    await expect(listLibraries()).rejects.toMatchObject({ status: 401 });
    expect(hasSession()).toBe(false);

    refuse();
    await expect(leaving).resolves.toBeNull();
    expect(signOuts).toBe(2);
    expect(hasSession()).toBe(false);
    expect(navigate).not.toHaveBeenCalled();
  });

  it("ends nothing when the cookie is another account's", async () => {
    const sent = signedIn([answer(409)], {
      ...held,
      user: { id: "other-id", username: "other", role: "user" },
    });
    await login("listener", "password");
    await expect(logout()).rejects.toMatchObject({ code: "session_changed" });
    // Not asked again as the other account, and nothing dropped here.
    expect(sent).toHaveLength(1);
    expect(hasSession()).toBe(true);
  });

  it("goes on naming the account it was asked for when the session changes meanwhile", async () => {
    // A renewal on the way puts another account's session in this document
    // while the sign-out is out. Asked whom the cookie signs in, it must not
    // take that account for its own and end its session.
    const other = {
      ...held,
      user: { id: "other-id", username: "other", role: "user" },
    };
    // biome-ignore lint/suspicious/noDocumentCookie: jsdom has no Cookie Store API.
    document.cookie = "waveflow-csrf=test-csrf; Path=/";
    const named: Array<string | null> = [];
    let refuse = () => {};
    const heldSignOut = new Promise<void>((resolve) => {
      refuse = resolve;
    });
    let reads = 0;
    vi.stubGlobal(
      "fetch",
      vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith("/web/auth/login")) {
          return new Response(JSON.stringify(held), { status: 200 });
        }
        // The cookie is the other account's by now.
        if (url.endsWith("/web/auth/refresh")) {
          return new Response(JSON.stringify(other), { status: 200 });
        }
        if (url.endsWith("/web/auth/logout")) {
          named.push(new Headers(init?.headers).get("x-waveflow-account"));
          if (named.length === 1) await heldSignOut;
          return new Response(null, { status: named.length === 1 ? 409 : 204 });
        }
        reads += 1;
        return reads === 1
          ? new Response(null, { status: 401 })
          : new Response("[]", { status: 200 });
      }),
    );
    await login("listener", "password");
    const leaving = logout();
    await vi.waitFor(() => expect(named).toHaveLength(1));
    // A read in the background, whose renewal installs the other session.
    await listLibraries();

    refuse();
    await expect(leaving).rejects.toMatchObject({ code: "session_changed" });
    expect(named).toEqual(["user-id"]);
  });

  it("ignores an address the browser should not open", async () => {
    answering(
      new Response(JSON.stringify({ end_session_url: "javascript:alert(1)" }), {
        status: 200,
      }),
    );
    await expect(logout()).resolves.toBeNull();
  });
});
