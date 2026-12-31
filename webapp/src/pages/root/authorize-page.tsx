import { useNavigate } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import {
  ApiError,
  authorize,
  currentUser,
  deniedRedirect,
  isAllowedRedirect,
  renewSession,
} from "../../api";
import { initial } from "../../lib/initial";
import { signOut } from "../../lib/sign-out";
import { useI18n } from "../../state/i18n";

/** Left by a sign-out the server did not answer, for the page read next. */
const UNCONFIRMED_SIGN_OUT = "waveflow.sign-out-unconfirmed";

/**
 * Reads this page again from the server.
 *
 * For every way out of this page that is not an answer: a renewal that
 * failed, a session ended between two askings, a sign-out the server did not
 * answer. Each leaves this document unsure of who is signed in, or holding
 * nothing of the session at all, and none of them is a state to offer
 * buttons in. A fresh document asks the session gate, which either draws the
 * page for whoever the cookie names or sends the browser to the sign-in page
 * with this address to come back to, the native client's request kept.
 */
function readAgain(): void {
  window.location.reload();
}

/**
 * Whether the page was read again because a sign-out went unanswered, asked
 * once. Only a moment old counts: the mark is left in the tab's storage, and
 * a browser the gate sent to sign in instead must not find it at a later
 * consent.
 */
function takeUnconfirmedSignOut(): boolean {
  try {
    const left = sessionStorage.getItem(UNCONFIRMED_SIGN_OUT);
    if (left === null) return false;
    sessionStorage.removeItem(UNCONFIRMED_SIGN_OUT);
    return Date.now() - Number(left) < 30_000;
  } catch {
    return false;
  }
}

/**
 * Consent screen for the native Authorization Code + PKCE flow.
 *
 * The desktop application opens this URL in the system browser with its PKCE
 * parameters; approving posts them back with the browser session attached and
 * follows the redirect the server computes.
 */
export function AuthorizePage() {
  const { t } = useI18n();
  const navigate = useNavigate();
  // The account the device would be linked to: the browser's session, which
  // on a shared browser is not always the person holding the device.
  const [user, setUser] = useState(currentUser);
  const params = new URLSearchParams(window.location.search);
  const clientId = params.get("client_id") ?? "";
  const redirectUri = params.get("redirect_uri") ?? "";
  const [error, setError] = useState<string | null>(() =>
    takeUnconfirmedSignOut() ? t("authorize.signOutFailed") : null,
  );
  const [busy, setBusy] = useState(false);

  // Refuse the whole screen when the target is one we would not navigate to:
  // failing here is clearer than offering a Cancel button that cannot honour
  // its own redirect.
  const missing =
    !clientId ||
    !redirectUri ||
    !params.get("code_challenge") ||
    !isAllowedRedirect(redirectUri);

  async function approve() {
    setBusy(true);
    setError(null);
    const request = {
      client_id: clientId,
      redirect_uri: redirectUri,
      code_challenge: params.get("code_challenge") ?? "",
      code_challenge_method: params.get("code_challenge_method") ?? "S256",
      state: params.get("state"),
      device_name: params.get("device_name") ?? clientId,
    };
    // Whose session this document holds now, which is not always the one the
    // page was drawn with: a call in the background may have renewed it from
    // the browser's cookie since, and the cookie may be another account's.
    // Read and sent in the same breath, so that the consent leaves as the
    // account named or not at all.
    const holder = currentUser();
    if (holder !== null && holder.id !== user?.id) {
      setUser(holder);
      setError(t("authorize.changed"));
      setBusy(false);
      return;
    }
    try {
      let response: { redirect_to: string };
      try {
        response = await authorize(request);
      } catch (failure) {
        if (!(failure instanceof ApiError) || failure.status !== 401) {
          throw failure;
        }
        // The session this page was drawn with is over. The browser's cookie
        // may be another account's by now, signed in from another tab, and
        // consenting with it would link the device to an account this page
        // never named. So the page renews, looks at who came back, and asks
        // again only when it is the account it showed.
        if (!(await renewSession())) {
          readAgain();
          return;
        }
        const now = currentUser();
        if (now?.id !== user?.id) {
          setUser(now);
          setError(t("authorize.changed"));
          setBusy(false);
          return;
        }
        try {
          response = await authorize(request);
        } catch (again) {
          if (!(again instanceof ApiError) || again.status !== 401) {
            throw again;
          }
          // Refused once more, with a session just renewed: it was ended in
          // between, and nothing here may go on as though it were good.
          readAgain();
          return;
        }
      }
      window.location.assign(response.redirect_to);
    } catch {
      setError(t("authorize.error"));
      setBusy(false);
    }
  }

  function deny() {
    if (!isAllowedRedirect(redirectUri)) return;
    window.location.assign(
      deniedRedirect(redirectUri, params.get("state"), window.location.origin),
    );
  }

  // Brought back by the browser's Back button from the provider's sign-out:
  // the page is the one that was left, its buttons closed and its account
  // the one just signed out. Read again from the server, the session gate
  // decides what this page is now.
  useEffect(() => {
    const restored = (event: PageTransitionEvent) => {
      if (event.persisted) window.location.reload();
    };
    window.addEventListener("pageshow", restored);
    return () => window.removeEventListener("pageshow", restored);
  }, []);

  async function switchAccount() {
    setBusy(true);
    setError(null);
    // The server signs out the session of the browser's cookie, which is not
    // always the one this page names: another tab may have signed another
    // account in since. Signing that one out would end somebody else's work
    // and leave the account shown signed in. So the page asks whose cookie it
    // is first, and signs out only the account it shows.
    if (!(await renewSession())) {
      readAgain();
      return;
    }
    const now = currentUser();
    if (now?.id !== user?.id) {
      setUser(now);
      setError(t("authorize.changed"));
      setBusy(false);
      return;
    }
    await signOut(
      () => navigate({ to: "/login" }),
      // Back to this very address once somebody else has signed in: the
      // request's parameters are the native client's, and it is waiting on
      // them.
      window.location.pathname + window.location.search,
      () => {
        // Said by the page that comes back, which is the one that knows
        // who is signed in.
        try {
          sessionStorage.setItem(UNCONFIRMED_SIGN_OUT, String(Date.now()));
        } catch {
          // Without storage the page comes back without the sentence.
        }
        readAgain();
      },
      user?.id,
    );
  }

  if (missing) {
    return (
      <section className="consent">
        <h2>{t("authorize.title")}</h2>
        <p className="error">{t("authorize.invalid")}</p>
      </section>
    );
  }

  return (
    <section className="consent">
      <h2>{t("authorize.client", { client: clientId })}</h2>
      <p className="muted">{t("authorize.detail")}</p>
      <p className="muted">{t("authorize.redirect", { url: redirectUri })}</p>
      {user ? (
        <p className="consent-account">
          <span className="account-initial" aria-hidden="true">
            {initial(user.username)}
          </span>
          {t("authorize.account", { username: user.username })}{" "}
          <button
            type="button"
            className="link"
            onClick={() => void switchAccount()}
            disabled={busy}
          >
            {t("authorize.switch")}
          </button>
        </p>
      ) : null}
      {error && <p className="error">{error}</p>}
      <div className="consent-actions">
        <button
          type="button"
          className="action-primary"
          onClick={() => void approve()}
          disabled={busy}
        >
          {busy ? t("authorize.busy") : t("authorize.approve")}
        </button>
        <button type="button" onClick={deny} disabled={busy}>
          {t("common.cancel")}
        </button>
      </div>
    </section>
  );
}
