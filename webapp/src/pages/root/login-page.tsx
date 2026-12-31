import { Link, useNavigate } from "@tanstack/react-router";
import { type FormEvent, useEffect, useState } from "react";

import {
  ApiError,
  bootstrapAdmin,
  login,
  ORIGIN_REJECTED,
  SETUP_TOKEN_REJECTED,
  type SignInMethods,
  safeInternalPath,
  setupRequired,
  signInMethods,
  startOidcSetup,
  startOidcSignIn,
} from "../../api";
import { EntryPage, EntryScene } from "../../components/layout/entry-page";
import { SourceOffer } from "../../components/layout/source-offer";
import { keptSongs, offlineSupported } from "../../lib/offline";
import { isOidcRefusal, OIDC_REFUSAL_MESSAGES } from "../../lib/oidc-refusals";
import { takeSetupTokenFromFragment } from "../../lib/setup-token-fragment";
import { clearSignedOut, signedOutJustNow } from "../../lib/signed-out";
import { type TranslationKey, useI18n } from "../../state/i18n";

/** What prints the drawn setup token beside the repository's compose file. */
const SETUP_TOKEN_COMMAND =
  "docker compose exec waveflow cat /data/setup-token";

type Translate = (
  key: TranslationKey,
  values?: Record<string, string | number>,
) => string;

/**
 * What to say when starting a sign-in fails. Shared by the button and the
 * automatic redirect, so a refusal is named the same way in both and neither
 * leaves the person with a silent failure.
 */
function startFailure(
  t: Translate,
  failure: unknown,
  providerName: string,
): string {
  const code = failure instanceof ApiError ? failure.code : undefined;
  return code === ORIGIN_REJECTED
    ? t("login.originError", { origin: window.location.origin })
    : code === SETUP_TOKEN_REJECTED
      ? t("login.setupTokenError")
      : code === "oidc_setup_closed"
        ? t("oidc.setupClosed")
        : code === "oidc_unavailable"
          ? t("oidc.unavailable")
          : t("login.oidcStartError", { name: providerName });
}

/**
 * A way to what this browser kept for offline listening (RFC-022), shown only
 * when it kept something: signed out, or with no server to sign in to, the
 * music already here still plays.
 */
function OfflineLink() {
  const { t } = useI18n();
  const [count, setCount] = useState(0);
  useEffect(() => {
    if (!offlineSupported()) return;
    let live = true;
    void keptSongs()
      .then((songs) => live && setCount(songs.length))
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, []);
  if (count === 0) return null;
  return (
    <p className="login-offline">
      <Link to="/offline">{t("login.offline", { count })}</Link>
    </p>
  );
}

/**
 * The identity provider's button (RFC-031), above the password form, or alone
 * when the server turned passwords off. Inside Home Assistant's panel it says
 * where to sign in instead: the provider sends the browser back to the
 * server's own address, whose cookies the panel never has.
 *
 * During setup it sets the server up instead, with the setup token: the
 * identity that comes back becomes the first administrator (decision 7).
 */
function ProviderSignIn({
  provider,
  busy,
  onStart,
  divider,
  setupMode,
}: {
  provider: NonNullable<SignInMethods["oidc"]>;
  busy: boolean;
  onStart: () => void;
  /** Whether a password form follows, which "or" introduces. */
  divider: boolean;
  /** Setup rather than sign-in: the label says so. */
  setupMode: boolean;
}) {
  const { t } = useI18n();
  if (!provider.available_here) {
    return (
      <p className="muted">
        {t("login.oidcElsewhere", { name: provider.name })}
      </p>
    );
  }
  return (
    <>
      <button
        type="button"
        className="login-provider"
        disabled={busy}
        onClick={onStart}
      >
        {busy
          ? t("login.wait")
          : t(setupMode ? "login.oidcSetupButton" : "login.oidcButton", {
              name: provider.name,
            })}
      </button>
      {divider ? (
        <p className="login-divider muted">{t("login.oidcOr")}</p>
      ) : null}
    </>
  );
}

/**
 * Sign-in, and first-run setup while the server has no account (RFC-019):
 * the setup token, filled from the URL fragment when a laptop server handed
 * it over, then the administrator's name and password.
 */
export function LoginPage() {
  const navigate = useNavigate();
  const { t } = useI18n();
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [setupToken, setSetupToken] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [setup, setSetup] = useState(false);
  const [setupKnown, setSetupKnown] = useState(false);
  const [methods, setMethods] = useState<SignInMethods | null>(null);
  const [providerBusy, setProviderBusy] = useState(false);

  // Whether this document was sent back here after signing out: the provider
  // may still have a session, so we must not redirect the person straight back
  // in. The flag is in memory (see `signed-out.ts`), so it covers this landing
  // and no later visit: coming back from the dashboard signs in again.
  const [justSignedOut, setJustSignedOut] = useState(signedOutJustNow);
  // Whether the provider refused this identity: show the error instead of
  // redirecting again into the same refusal. A known refusal is said in the
  // reader's language; an unknown one (from a newer server) still stops the
  // redirect and falls back to the generic failure message.
  const oidcError =
    new URLSearchParams(window.location.search).get("oidc_error") ?? null;
  const oidcErrorMessage = oidcError
    ? t(
        isOidcRefusal(oidcError)
          ? OIDC_REFUSAL_MESSAGES[oidcError]
          : "oidc.failed",
      )
    : null;

  // Back from the provider's page, the browser may restore this one from its
  // back/forward cache, as it was when it left: busy. Only such a restore
  // frees the button; while `start` is pending it stays held.
  useEffect(() => {
    const restored = (event: PageTransitionEvent) => {
      if (event.persisted) setProviderBusy(false);
    };
    window.addEventListener("pageshow", restored);
    return () => window.removeEventListener("pageshow", restored);
  }, []);

  useEffect(() => {
    void setupRequired().then(
      (isSetup) => {
        setSetup(isSetup);
        setSetupKnown(true);
      },
      // Without an answer, leave the automatic redirect off: starting a
      // sign-in for a server that may still need setting up cannot help.
      () => undefined,
    );
    // Without an answer, the password form alone, as before RFC-031.
    void signInMethods().then(setMethods, () => setMethods(null));
  }, []);

  // Unless the server says otherwise, as before RFC-031: a server that has
  // turned passwords off says so (decision 7), and offers its provider alone.
  const passwords = methods?.password !== false;
  const autostart = methods?.autostart ?? false;

  // With passwords off, sign in through the provider at once: no button to
  // click, the browser goes straight there. We never start setup
  // automatically — that needs a token the user has to paste in.
  useEffect(() => {
    if (passwords || !methods?.oidc?.available_here || !autostart) return;
    if (
      !setupKnown ||
      setup ||
      error ||
      providerBusy ||
      justSignedOut ||
      oidcError
    )
      return;
    // A start that answers after this page is gone (the offline listening
    // link, say) must not pull the person away from where they went.
    let left = false;
    (async () => {
      try {
        // Inside the `try`, as in `startProvider`: a browser that refuses
        // storage is told so like any other failed start.
        const returnTo = sessionStorage.getItem("waveflow.after-login");
        const address = await startOidcSignIn(returnTo);
        if (!left) window.location.assign(address);
      } catch (failure) {
        if (left) return;
        setError(
          startFailure(t, failure, methods?.oidc?.name ?? "OpenID Connect"),
        );
      }
    })();
    return () => {
      left = true;
    };
  }, [
    passwords,
    methods,
    autostart,
    error,
    providerBusy,
    setup,
    setupKnown,
    justSignedOut,
    oidcError,
    t,
  ]);

  // The token a laptop server hands over in the fragment on its first start.
  // Taken once, whether or not setup turns out to be open, so it never stays
  // in the address bar; a second run of the effect finds nothing and leaves
  // the field as the first one filled it.
  useEffect(() => {
    const handed = takeSetupTokenFromFragment();
    if (handed) setSetupToken(handed);
  }, []);

  /**
   * To the provider: to sign in, or during setup to set the server up with
   * the token, the identity that comes back becoming the first administrator
   * (RFC-031 decision 7). The button and, with passwords off, the form's own
   * submission both come here.
   */
  async function startProvider() {
    const provider = methods?.oidc;
    if (!provider?.available_here) return;
    // An explicit sign-in: the post-sign-out suppression is over.
    clearSignedOut();
    setJustSignedOut(false);
    setProviderBusy(true);
    setError(null);
    try {
      // The address a desktop's `/authorize?…` left before the detour
      // through sign-in: the server checks it and seals it into the attempt.
      // Kept until the sign-in succeeds, so a retry after a refusal still
      // goes back to the desktop's consent.
      const returnTo = sessionStorage.getItem("waveflow.after-login");
      window.location.assign(
        setup
          ? await startOidcSetup(setupToken)
          : await startOidcSignIn(returnTo),
      );
    } catch (failure) {
      const code = failure instanceof ApiError ? failure.code : undefined;
      setError(startFailure(t, failure, provider.name));
      // Set up by someone else meanwhile: ask again, so the page offers the
      // sign-in rather than a setup that can only fail again.
      if (code === "oidc_setup_closed") {
        void setupRequired().then(setSetup, () => undefined);
      }
      setProviderBusy(false);
    }
  }

  /** A refused address, said as such, whichever request it refused. */
  const refusedAddress = (failure: unknown) =>
    failure instanceof ApiError && failure.message === ORIGIN_REJECTED
      ? t("login.originError", { origin: window.location.origin })
      : null;

  async function submit(event: FormEvent) {
    event.preventDefault();
    // With passwords off there is no password to send: Enter in the token
    // field goes where the button goes.
    if (!passwords) {
      await startProvider();
      return;
    }
    // A password sign-in is an explicit sign-in too.
    clearSignedOut();
    setJustSignedOut(false);
    setBusy(true);
    setError(null);
    try {
      if (setup) {
        try {
          await bootstrapAdmin(username, password, setupToken);
          setSetup(false);
          setSetupToken("");
        } catch (failure) {
          setError(
            refusedAddress(failure) ??
              (failure instanceof ApiError &&
              failure.message === SETUP_TOKEN_REJECTED
                ? t("login.setupTokenError")
                : t("login.setupError")),
          );
          return;
        }
      }
      try {
        await login(username, password);
      } catch (failure) {
        setError(refusedAddress(failure) ?? t("login.error"));
        return;
      }
      const next = safeInternalPath(
        sessionStorage.getItem("waveflow.after-login"),
      );
      sessionStorage.removeItem("waveflow.after-login");
      if (next) window.location.assign(next);
      else await navigate({ to: "/" });
    } finally {
      setBusy(false);
    }
  }

  return (
    <EntryPage>
      <EntryScene className="login-scene">
        <form className="entry-card" onSubmit={submit}>
          <span className="eyebrow">{t("login.server")}</span>
          <h1>{setup ? t("login.createAdmin") : t("login.welcome")}</h1>
          {setup ? <p className="muted">{t("login.setupDetail")}</p> : null}
          {!setup && methods?.oidc ? (
            <ProviderSignIn
              provider={methods.oidc}
              busy={providerBusy}
              onStart={() => void startProvider()}
              divider={passwords}
              setupMode={false}
            />
          ) : null}
          {setup ? (
            <label>
              {t("login.setupToken")}
              <input
                value={setupToken}
                onChange={(event) => setSetupToken(event.target.value)}
                autoComplete="off"
                spellCheck={false}
                aria-describedby="setup-token-hint"
                required
              />
              <span id="setup-token-hint" className="muted">
                {t("login.setupTokenHint")}{" "}
                {/* The command itself, untranslated: most first runs are a
                    compose file, and its log names a path inside a volume
                    the host cannot open. */}
                {t("login.setupTokenDocker")}{" "}
                <code className="setup-token-command">
                  {SETUP_TOKEN_COMMAND}
                </code>
              </span>
            </label>
          ) : null}
          {setup && methods?.oidc ? (
            <ProviderSignIn
              provider={methods.oidc}
              busy={providerBusy}
              onStart={() => void startProvider()}
              divider={passwords}
              setupMode={true}
            />
          ) : null}
          {passwords ? (
            <>
              <label>
                {t("login.username")}
                <input
                  value={username}
                  onChange={(event) => setUsername(event.target.value)}
                  autoComplete="username"
                  required
                />
              </label>
              <label>
                {t("login.password")}
                <input
                  type="password"
                  value={password}
                  onChange={(event) => setPassword(event.target.value)}
                  autoComplete={setup ? "new-password" : "current-password"}
                  minLength={setup ? 12 : undefined}
                  required
                />
              </label>
            </>
          ) : null}
          {error && <p className="error">{error}</p>}
          {oidcErrorMessage && <p className="error">{oidcErrorMessage}</p>}
          {passwords ? (
            <button type="submit" disabled={busy}>
              {busy
                ? t("login.wait")
                : setup
                  ? t("login.create")
                  : t("login.signIn")}
            </button>
          ) : null}
        </form>
        <div className="login-story" aria-hidden="true">
          <span className="eyebrow">{t("login.heroEyebrow")}</span>
          <p className="login-story-title">{t("login.heroTitle")}</p>
          <p>{t("login.heroDetail")}</p>
        </div>
      </EntryScene>
      <OfflineLink />
      <SourceOffer />
    </EntryPage>
  );
}
