import { Link } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";

import {
  ApiError,
  completeOidcSignIn,
  type KeptAttempt,
  takeOidcAttempt,
} from "../../api";
import { EntryPage, EntryScene } from "../../components/layout/entry-page";
import {
  isOidcRefusal,
  OIDC_REFUSAL_MESSAGES,
  type OidcRefusal,
} from "../../lib/oidc-refusals";
import { useI18n } from "../../state/i18n";

const refusalOf = (failure: unknown): OidcRefusal => {
  const code = failure instanceof ApiError ? (failure.code ?? null) : null;
  return isOidcRefusal(code) ? code : "oidc_unavailable";
};

/**
 * Where the identity provider sends the browser back (RFC-031 decision 3):
 * `<public URL>/login/oidc?code&state`. The page takes this tab's attempt for
 * that `state`, clears the code from the address bar, and completes the
 * sign-in — or the link — with a same-origin call; the server never sees the
 * code in a URL.
 */
export function OidcReturnPage() {
  const { t } = useI18n();
  const [refusal, setRefusal] = useState<OidcRefusal | null>(null);
  const [purpose, setPurpose] = useState<KeptAttempt["purpose"]>("sign_in");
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
    setPurpose(attempt.purpose ?? "sign_in");
    completeOidcSignIn({
      flow: attempt.flow,
      binding: attempt.binding,
      state,
      code: query.get("code"),
      error: query.get("error"),
    }).then(
      (returnTo) => {
        // Signed in: the address left by the detour has been used. A link
        // from Settings leaves it alone: nothing detoured through sign-in.
        if (attempt.purpose !== "link") {
          sessionStorage.removeItem("waveflow.after-login");
        }
        window.location.assign(returnTo);
      },
      (failure: unknown) => {
        const code = refusalOf(failure);
        setRefusal(code);
        // Stay on this page and show the error so the user can retry
        // manually instead of being stuck in a redirect loop if automatic
        // sign-in were on.
      },
    );
  }, []);

  const link = purpose === "link";
  return (
    <EntryPage>
      <EntryScene>
        <section className="entry-card" aria-live="polite">
          <span className="eyebrow">{t("login.server")}</span>
          {refusal ? (
            <>
              <p className="error">{t(OIDC_REFUSAL_MESSAGES[refusal])}</p>
              {link ? (
                <Link className="entry-action" to="/settings">
                  {t("identity.backToSettings")}
                </Link>
              ) : (
                <Link
                  className="entry-action"
                  to="/login"
                  search={{ oidc_error: refusal }}
                >
                  {t("oidc.back")}
                </Link>
              )}
            </>
          ) : (
            <p className="muted">
              {t(link ? "identity.linking" : "oidc.working")}
            </p>
          )}
        </section>
      </EntryScene>
    </EntryPage>
  );
}
