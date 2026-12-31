// The account's link to the identity provider (RFC-031 decision 5).

import { useQuery } from "@tanstack/react-query";
import { type FormEvent, useEffect, useState } from "react";

import { ApiError, startOidcLink, unlinkOwnOidc } from "../../api";
import { ownOidcLinkQuery, signInMethodsQuery } from "../../api/queries";
import { useReload } from "../../components/layout/page-shell";
import { type Locale, useI18n } from "../../state/i18n";

function when(milliseconds: number, locale: Locale): string {
  return new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(milliseconds));
}

/**
 * Whether this account is linked to the provider, *Link* and *Unlink*.
 * Nothing at all on a server without a provider: there is nothing to link to.
 *
 * Linking is a round trip through the provider, from this session: the
 * server links only if the session is still live when the provider answers.
 * Unlinking asks for the account's password, since it is the one gesture that
 * could leave its owner with no way in.
 */
export function IdentityProviderPanel() {
  const { locale, t } = useI18n();
  const reload = useReload(ownOidcLinkQuery().queryKey);
  const { data: value, error } = useQuery(ownOidcLinkQuery());
  // Inside Home Assistant's ingress `start` is refused, as at sign-in: the
  // provider can only send the browser back to the server's own address.
  const { data: methods } = useQuery(signInMethodsQuery());
  const [busy, setBusy] = useState(false);
  const [arming, setArming] = useState(false);
  const [password, setPassword] = useState("");
  const [failed, setFailed] = useState<string | null>(null);

  // Back from the provider's page, the browser may restore this page from its
  // back/forward cache, busy as it left it.
  useEffect(() => {
    const restored = (event: PageTransitionEvent) => {
      if (event.persisted) setBusy(false);
    };
    window.addEventListener("pageshow", restored);
    return () => window.removeEventListener("pageshow", restored);
  }, []);

  if (error) {
    return (
      <article className="settings-panel settings-half identity-panel">
        <h3>{t("identity.title")}</h3>
        <p className="error" role="alert">
          {t("common.loadError")}
        </p>
      </article>
    );
  }
  // Nothing while it is not known either: most servers have no provider, and
  // a card that stands in for the wait would only appear to go away again.
  if (!value) return null;
  const provider = value.provider;

  /** The refusal said in words, whichever request it came from. */
  const said = (failure: unknown, otherwise: string) => {
    const code = failure instanceof ApiError ? failure.code : undefined;
    if (code === "interactive_session_required")
      return t("identity.signInAgain");
    if (code === "oidc_link_conflict") return t("identity.alreadyLinked");
    if (code === "password_incorrect") return t("identity.wrongPassword");
    return otherwise;
  };

  async function link() {
    setFailed(null);
    setBusy(true);
    try {
      window.location.assign(await startOidcLink());
    } catch (failure) {
      setFailed(said(failure, t("identity.linkError", { provider })));
      setBusy(false);
    }
  }

  async function unlink(event: FormEvent) {
    event.preventDefault();
    setFailed(null);
    setBusy(true);
    try {
      await unlinkOwnOidc(password);
      setPassword("");
      setArming(false);
      reload();
    } catch (failure) {
      setFailed(said(failure, t("identity.unlinkError")));
    } finally {
      setBusy(false);
    }
  }

  return (
    <article className="settings-panel settings-half identity-panel">
      <h3>{t("identity.title")}</h3>
      <p className="muted">{t("identity.detail", { provider })}</p>
      {value.link ? (
        <>
          <p className="muted">
            <small>
              {t("identity.linked", {
                when: when(value.link.linked_at, locale),
              })}
              {value.link.last_sign_in_at ? (
                <>
                  {" · "}
                  {t("identity.lastSignIn", {
                    when: when(value.link.last_sign_in_at, locale),
                  })}
                </>
              ) : null}
            </small>
          </p>
          {value.created_by_provider ? (
            // No password its owner knows: the server would refuse the form.
            <p className="muted">{t("identity.unlinkAskAdmin")}</p>
          ) : arming ? (
            <form
              className="inline-form"
              onSubmit={(event) => void unlink(event)}
            >
              <input
                type="password"
                value={password}
                onChange={(event) => setPassword(event.target.value)}
                placeholder={t("identity.password")}
                aria-label={t("identity.password")}
                autoComplete="current-password"
                required
              />
              <button type="submit" className="danger" disabled={busy}>
                {t("identity.confirmUnlink", { provider })}
              </button>
              <button type="button" onClick={() => setArming(false)}>
                {t("common.cancel")}
              </button>
            </form>
          ) : (
            <button
              type="button"
              className="danger"
              onClick={() => setArming(true)}
            >
              {t("identity.unlink")}
            </button>
          )}
          {arming ? (
            <p className="muted">
              <small>{t("identity.unlinkDetail")}</small>
            </p>
          ) : null}
        </>
      ) : (
        <>
          <p className="muted">{t("identity.none", { provider })}</p>
          {methods?.oidc?.available_here === false ? (
            <p className="muted">{t("identity.linkElsewhere", { provider })}</p>
          ) : (
            <button type="button" disabled={busy} onClick={() => void link()}>
              {busy ? t("login.wait") : t("identity.link", { provider })}
            </button>
          )}
        </>
      )}
      {failed ? (
        <p className="error" role="alert">
          {failed}
        </p>
      ) : null}
    </article>
  );
}
