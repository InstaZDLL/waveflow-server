import { Link } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";

import { ApiError, startOidcInvitation } from "../../api";
import { useI18n } from "../../state/i18n";

/**
 * Where an administrator's invitation to link an account opens (RFC-031
 * decision 5): `/login/oidc/invitation#<secret>`. The secret is in the
 * fragment, which no request carries; the page takes it, clears it from the
 * address bar, and sends the browser to the provider. The identity that comes
 * back is linked to the invited account, and signed in to it.
 */
export function OidcInvitationPage() {
  const { t } = useI18n();
  const [failed, setFailed] = useState<"invalid" | "unavailable" | null>(null);
  const ran = useRef(false);

  useEffect(() => {
    if (ran.current) return;
    ran.current = true;
    const secret = window.location.hash.slice(1);
    window.history.replaceState(null, "", window.location.pathname);
    if (!secret) {
      setFailed("invalid");
      return;
    }
    startOidcInvitation(secret).then(
      (address) => window.location.assign(address),
      (failure: unknown) =>
        setFailed(
          failure instanceof ApiError && failure.code === "oidc_failed"
            ? "invalid"
            : "unavailable",
        ),
    );
  }, []);

  return (
    <main className="centered">
      <section className="card login-card" aria-live="polite">
        <span className="eyebrow">{t("login.server")}</span>
        {failed ? (
          <>
            <p className="error">
              {t(
                failed === "invalid"
                  ? "identity.invitationInvalid"
                  : "oidc.unavailable",
              )}
            </p>
            <Link to="/login">{t("oidc.back")}</Link>
          </>
        ) : (
          <p className="muted">{t("identity.invitationOpening")}</p>
        )}
      </section>
    </main>
  );
}
