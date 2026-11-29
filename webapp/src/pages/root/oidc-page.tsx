import { Link } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";

import { ApiError, completeOidcSignIn, takeOidcAttempt } from "../../api";
import { useI18n } from "../../state/i18n";

/** The refusals the server names (RFC-031 decision 11), and their message. */
const MESSAGES = {
  oidc_failed: "oidc.failed",
  oidc_cancelled: "oidc.cancelled",
  oidc_unavailable: "oidc.unavailable",
  oidc_not_allowed: "oidc.notAllowed",
  oidc_account_unavailable: "oidc.accountUnavailable",
} as const;

type Refusal = keyof typeof MESSAGES;

const refusalOf = (failure: unknown): Refusal =>
  failure instanceof ApiError && failure.code && failure.code in MESSAGES
    ? (failure.code as Refusal)
    : "oidc_unavailable";

/**
 * Where the identity provider sends the browser back (RFC-031 decision 3):
 * `<public URL>/login/oidc?code&state`. The page takes this tab's attempt for
 * that `state`, clears the code from the address bar, and completes the
 * sign-in with a same-origin call; the server never sees the code in a URL.
 */
export function OidcReturnPage() {
  const { t } = useI18n();
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  // Once per page: React may run an effect twice in development, and the
  // second run would find the address already cleared.
  const ran = useRef(false);

  useEffect(() => {
    if (ran.current) return;
    ran.current = true;
    const query = new URLSearchParams(window.location.search);
    const state = query.get("state");
    window.history.replaceState(null, "", window.location.pathname);
    const attempt = state ? takeOidcAttempt(state) : null;
    // Not started in this tab, already presented, or expired: nothing to
    // send, and the server is not asked.
    if (!state || !attempt) {
      setRefusal("oidc_failed");
      return;
    }
    completeOidcSignIn({
      flow: attempt.flow,
      binding: attempt.binding,
      state,
      code: query.get("code"),
      error: query.get("error"),
    }).then(
      (returnTo) => {
        // Signed in: the address left by the detour has been used.
        sessionStorage.removeItem("waveflow.after-login");
        window.location.assign(returnTo);
      },
      (failure: unknown) => setRefusal(refusalOf(failure)),
    );
  }, []);

  return (
    <main className="centered">
      <section className="card login-card" aria-live="polite">
        <span className="eyebrow">{t("login.server")}</span>
        {refusal ? (
          <>
            <p className="error">{t(MESSAGES[refusal])}</p>
            <Link to="/login">{t("oidc.back")}</Link>
          </>
        ) : (
          <p className="muted">{t("oidc.working")}</p>
        )}
      </section>
    </main>
  );
}
