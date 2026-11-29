import { call } from "./client";

/** How the sign-in page offers to sign in (RFC-031). */
export type SignInMethods = {
  password: boolean;
  /** The identity provider, when the server has one. */
  oidc: { name: string; available_here: boolean } | null;
};

export const signInMethods = () =>
  call<SignInMethods>("/api/v2/web/auth/methods", {}, false);

type Started = {
  redirect_to: string;
  state: string;
  flow: string;
  binding: string;
  expires_at: number;
};

/** One attempt, as this tab keeps it until the provider sends it back. */
export type KeptAttempt = {
  flow: string;
  binding: string;
  expires_at: number;
};

/**
 * Where an attempt waits, keyed by its `state`. `sessionStorage` belongs to
 * this origin — scheme, host and port — and to this tab, so no other service
 * on the host can plant an attempt, and two attempts never overwrite each
 * other (RFC-031 decision 3).
 */
const KEY = "waveflow.oidc.";

/**
 * Starts a sign-in through the identity provider and returns the address to
 * navigate to. `returnTo` is a path inside the client — a desktop's
 * `/authorize?…` — which the server checks and seals.
 */
export async function startOidcSignIn(
  returnTo: string | null,
): Promise<string> {
  const started = await call<Started>(
    "/api/v2/web/auth/oidc/start",
    {
      method: "POST",
      body: JSON.stringify({
        purpose: "sign_in",
        device_name: "WaveFlow Web",
        return_to: returnTo,
      }),
    },
    false,
  );
  const kept: KeptAttempt = {
    flow: started.flow,
    binding: started.binding,
    expires_at: started.expires_at,
  };
  sessionStorage.setItem(KEY + started.state, JSON.stringify(kept));
  return started.redirect_to;
}

/** How long past its expiry an abandoned attempt is kept in the tab. */
const STALE_AFTER_MS = 24 * 60 * 60 * 1_000;

/**
 * Takes the attempt the provider sent `state` back for, removing it and only
 * it, so a reload has nothing to present and no other attempt is touched.
 * `null` when this tab holds none.
 *
 * Whether it is still valid is the server's to say: `expires_at` is on the
 * server's clock, which this browser's may not match, and `complete` checks
 * it again. Other attempts are dropped only when unreadable or a day past
 * their expiry, a margin no clock drifts by.
 */
export function takeOidcAttempt(
  state: string,
  now: number = Date.now(),
): KeptAttempt | null {
  let taken: KeptAttempt | null = null;
  for (let index = sessionStorage.length - 1; index >= 0; index -= 1) {
    const key = sessionStorage.key(index);
    if (!key?.startsWith(KEY)) continue;
    let kept: KeptAttempt | null = null;
    try {
      kept = JSON.parse(sessionStorage.getItem(key) ?? "null");
    } catch {
      kept = null;
    }
    if (key === KEY + state) {
      sessionStorage.removeItem(key);
      if (kept?.flow && kept.binding) taken = kept;
    } else if (!kept || kept.expires_at + STALE_AFTER_MS <= now) {
      sessionStorage.removeItem(key);
    }
  }
  return taken;
}
