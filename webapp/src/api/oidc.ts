import { ApiError, call } from "./client";

/** How the sign-in page offers to sign in (RFC-031). */
export type SignInMethods = {
  password: boolean;
  /** Whether people sign in through the provider at once, without being
   * offered a button. `WAVEFLOW_OIDC_AUTOSTART`, off by default. */
  autostart: boolean;
  /** The identity provider, when the server has one. */
  oidc: { name: string; available_here: boolean } | null;
  /**
   * The one origin the browser sign-in is accepted at, when the server has a
   * public URL. For native clients; this page is told of a wrong address by
   * the refusal itself.
   */
  public_url?: string;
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
  /**
   * When this tab kept it, on this browser's clock. The attempt's expiry is
   * on the server's, and the two are never compared here.
   */
  kept_at: number;
  /**
   * What it was started for, so the return page says the right thing and
   * offers the right way back. Absent from an attempt kept before links
   * existed, which was a sign-in.
   */
  purpose?: "sign_in" | "link" | "invitation";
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
export const startOidcSignIn = (returnTo: string | null) =>
  startAttempt({ purpose: "sign_in", return_to: returnTo }, false);

/**
 * Starts linking the account signed in to the provider (RFC-031 decision 5),
 * from Settings, and returns the address to navigate to. The session's bearer
 * goes with it: the server seals the session, and links only if it is still
 * live when the provider answers.
 */
export const startOidcLink = () =>
  startAttempt({ purpose: "link", return_to: "/settings" }, true);

/**
 * Starts the link an administrator's invitation offers, for whoever opened
 * it, and returns the address to navigate to.
 */
export const startOidcInvitation = (invitation: string) =>
  startAttempt({ purpose: "link", invitation }, false);

/**
 * Sets the server up through the provider (RFC-031 decision 7): the identity
 * that comes back becomes the first administrator, signed in. The setup token
 * is checked before the browser leaves for the provider.
 */
export const startOidcSetup = (setupToken: string) =>
  startAttempt(
    { purpose: "setup", setup_token: setupToken, return_to: "/" },
    false,
  );

async function startAttempt(
  request: Record<string, unknown>,
  renew: boolean,
): Promise<string> {
  const started = await call<Started>(
    "/api/v2/web/auth/oidc/start",
    {
      method: "POST",
      body: JSON.stringify({ device_name: "WaveFlow Web", ...request }),
    },
    renew,
  );
  const kept: KeptAttempt = {
    flow: started.flow,
    binding: started.binding,
    kept_at: Date.now(),
    purpose:
      request.purpose !== "link"
        ? "sign_in"
        : request.invitation
          ? "invitation"
          : "link",
  };
  sessionStorage.setItem(KEY + started.state, JSON.stringify(kept));
  return started.redirect_to;
}

/**
 * How long this tab keeps an attempt nobody came back for, by its own clock:
 * a day, where an attempt lives ten minutes on the server's.
 */
const STALE_AFTER_MS = 24 * 60 * 60 * 1_000;

/**
 * Takes the attempt the provider sent `state` back for, removing it and only
 * it, so a reload has nothing to present and no other attempt is touched.
 * `null` when this tab holds none.
 *
 * Whether it is still valid is the server's to say: `expires_at` is on the
 * server's clock, which this browser's may not match, and `complete` checks
 * it again. Other attempts are dropped only when unreadable, or kept a day
 * ago by this tab's clock, which compares two readings of the same clock and
 * so holds however far it drifts from the server's.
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
    } else if (!kept || now - kept.kept_at >= STALE_AFTER_MS) {
      sessionStorage.removeItem(key);
    }
  }
  return taken;
}

/** An account's link to an identity at the provider. */
export type OidcLink = {
  subject: string;
  linked_at: number;
  last_sign_in_at: number | null;
};

/** The account signed in, and its link under the configured provider. */
export type OwnOidcLink = {
  provider: string;
  link: OidcLink | null;
  /** The provider created the account: no password to unlink with. */
  created_by_provider: boolean;
};

/** `null` when the server has no provider: there is nothing to link to. */
export async function ownOidcLink(): Promise<OwnOidcLink | null> {
  try {
    return await call<OwnOidcLink>("/api/v2/account/oidc");
  } catch (failure) {
    if (failure instanceof ApiError && failure.status === 404) return null;
    throw failure;
  }
}

/**
 * Removes the account's own link. The password is asked because unlinking is
 * the one gesture that could leave its owner with no way in; a wrong one
 * answers `password_incorrect`.
 */
export const unlinkOwnOidc = (password: string) =>
  call<void>("/api/v2/account/oidc", {
    method: "DELETE",
    body: JSON.stringify({ password }),
  });

/** An invitation's address, shown once: its secret is in the fragment. */
export const issueOidcInvitation = (username: string) =>
  call<{ address: string; expires_at: number }>(
    `/api/v2/admin/users/${encodeURIComponent(username)}/oidc/invitation`,
    { method: "POST" },
  );

/** Links an account to the `sub` an administrator typed. */
export const linkOidcSubject = (username: string, subject: string) =>
  call<void>(`/api/v2/admin/users/${encodeURIComponent(username)}/oidc`, {
    method: "PUT",
    body: JSON.stringify({ subject }),
  });

/** Removes an account's link, asking no password. */
export const unlinkOidc = (username: string) =>
  call<void>(`/api/v2/admin/users/${encodeURIComponent(username)}/oidc`, {
    method: "DELETE",
  });
