// One account's link to the identity provider, as an administrator manages
// it (RFC-031 decision 5): who it is linked to, an invitation, a typed `sub`,
// and the unlink.

import { useQuery } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";

import {
  ApiError,
  issueOidcInvitation,
  linkOidcSubject,
  type User,
  unlinkOidc,
} from "../../../api";
import { administrationQuery, signInMethodsQuery } from "../../../api/queries";
import { useReload } from "../../../components/layout/page-shell";
import { type Locale, useI18n } from "../../../state/i18n";

function when(milliseconds: number, locale: Locale): string {
  return new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(milliseconds));
}

/** Nothing on a server without a provider: there is nothing to link to. */
export function IdentityLinkPanel({ user }: { user: User }) {
  const { locale, t } = useI18n();
  const reload = useReload(administrationQuery().queryKey);
  const { data: methods } = useQuery(signInMethodsQuery());
  const [subject, setSubject] = useState("");
  const [invitation, setInvitation] = useState<{
    address: string;
    expires_at: number;
  } | null>(null);
  const [arming, setArming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  if (!methods?.oidc) return null;

  /** One request at a time, and its refusal said in words. */
  async function act(work: () => Promise<void>) {
    setFailed(null);
    setBusy(true);
    try {
      await work();
    } catch (failure) {
      const status = failure instanceof ApiError ? failure.status : 0;
      setFailed(
        status === 409
          ? t("identity.conflict")
          : status === 422
            ? t("identity.invalidSubject")
            : t("identity.adminError"),
      );
    } finally {
      setBusy(false);
    }
  }

  const invite = () =>
    act(async () => {
      setInvitation(await issueOidcInvitation(user.username));
    });
  const link = (event: FormEvent) => {
    event.preventDefault();
    void act(async () => {
      await linkOidcSubject(user.username, subject);
      setSubject("");
      reload();
    });
  };
  const unlink = () =>
    act(async () => {
      await unlinkOidc(user.username);
      setArming(false);
      reload();
    });

  // One line per thing said, each on its own: the heading and the state, then
  // the note on the role, then the actions. Laid out as a row of everything,
  // the long `sub`, the hint and the buttons ran into one another.
  return (
    <div className="identity-link">
      <p className="identity-link-state">
        <strong>{t("identity.adminTitle")}</strong>
        {user.oidc ? (
          <span className="muted">
            {t("identity.adminLinked", { subject: user.oidc.subject })}
            {user.oidc.last_sign_in_at ? (
              <>
                {" · "}
                {t("identity.lastSignIn", {
                  when: when(user.oidc.last_sign_in_at, locale),
                })}
              </>
            ) : null}
          </span>
        ) : (
          <span className="muted">{t("identity.adminNone")}</span>
        )}
      </p>
      {user.oidc ? (
        <>
          {user.role_managed_by_provider ? (
            <p className="muted">
              <small>{t("identity.roleManaged")}</small>
            </p>
          ) : null}
          {arming ? (
            <>
              <p className="notice">
                {user.created_by_provider
                  ? t("identity.createdByProvider")
                  : t("identity.adminUnlinkWarning")}
              </p>
              <div className="actions">
                <button
                  type="button"
                  className="danger"
                  disabled={busy}
                  onClick={() => void unlink()}
                >
                  {t("identity.adminUnlinkConfirm", {
                    username: user.username,
                  })}
                </button>
                <button type="button" onClick={() => setArming(false)}>
                  {t("common.cancel")}
                </button>
              </div>
            </>
          ) : (
            <div className="actions">
              <button
                type="button"
                className="danger"
                onClick={() => setArming(true)}
              >
                {t("identity.adminUnlink")}
              </button>
            </div>
          )}
        </>
      ) : (
        <>
          <form className="identity-link-subject" onSubmit={link}>
            <input
              value={subject}
              onChange={(event) => setSubject(event.target.value)}
              placeholder={t("identity.subject")}
              aria-label={`${t("identity.subject")} — ${user.username}`}
              spellCheck={false}
              autoComplete="off"
              required
            />
            <button type="submit" disabled={busy}>
              {t("identity.linkSubject")}
            </button>
            {/* Offered only while unlinked: an account already linked would
                refuse the identity that comes back. */}
            <button type="button" disabled={busy} onClick={() => void invite()}>
              {t("identity.invite")}
            </button>
          </form>
          <p className="muted">
            <small>{t("identity.subjectHint")}</small>
          </p>
        </>
      )}
      {invitation ? (
        <output className="secret-output">
          {t("identity.inviteOnce", {
            when: when(invitation.expires_at, locale),
          })}{" "}
          <code>{invitation.address}</code>
        </output>
      ) : null}
      {failed ? <span className="error">{failed}</span> : null}
    </div>
  );
}
