// Manage › Accounts: creating one, and what each holds and may do.

import { useQuery } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";

import {
  createUser,
  currentUser,
  setUserDisabled,
  type User,
} from "../../../api";
import { administrationQuery, signInMethodsQuery } from "../../../api/queries";
import {
  Loading,
  PageHeader,
  useReload,
} from "../../../components/layout/page-shell";
import { useI18n } from "../../../state/i18n";
import { AccountRemoval } from "./account-removal";
import { ApiTokensPanel, CredentialForm } from "./credentials";
import { IdentityLinkPanel } from "./identity";

export function AccountsPage() {
  const signedInUser = currentUser();
  const { t } = useI18n();
  const reload = useReload(administrationQuery().queryKey);
  const [adminError, setAdminError] = useState<string | null>(null);
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [subject, setSubject] = useState("");
  const [userBusy, setUserBusy] = useState(false);
  const { data: value, error } = useQuery(administrationQuery());
  const {
    data: methods,
    isError: methodsFailed,
    refetch: retryMethods,
  } = useQuery(signInMethodsQuery());
  const header = (
    <PageHeader
      kicker={t("nav.group.server")}
      title={t("admin.accounts")}
      detail={t("manage.accountsDetail")}
    />
  );
  if (!value) {
    return (
      <section className="admin-page">
        {header}
        <Loading error={error} />
      </section>
    );
  }
  const [, users] = value;
  // Passwords unless the server says they are off (RFC-031 decision 7): an
  // account is then made without one, and signs in through the provider.
  const passwords = methods?.password !== false;
  const provider = methods?.oidc?.name ?? null;
  // Before a switch to the provider alone, who would be locked out by it.
  const unlinked = provider
    ? users.filter((user) => !user.oidc && !user.disabled)
    : [];

  async function addUser(event: FormEvent) {
    event.preventDefault();
    setUserBusy(true);
    setAdminError(null);
    try {
      await createUser(
        username,
        passwords
          ? { web_password: password }
          : { oidc_subject: subject.trim() || undefined },
        "user",
      );
      setUsername("");
      setPassword("");
      setSubject("");
      reload();
    } catch {
      setAdminError(t("admin.accountError"));
    } finally {
      setUserBusy(false);
    }
  }

  async function toggleUser(user: User) {
    setAdminError(null);
    try {
      await setUserDisabled(user.username, !user.disabled);
      reload();
    } catch {
      setAdminError(t("admin.statusError"));
    }
  }

  return (
    <section className="admin-page">
      {header}
      {adminError ? <p className="error">{adminError}</p> : null}
      <article className="admin-panel admin-new">
        <h3>{t("manage.newAccount")}</h3>
        <form className="inline-form" onSubmit={(event) => void addUser(event)}>
          <input
            value={username}
            onChange={(event) => setUsername(event.target.value)}
            placeholder={t("login.username")}
            aria-label={t("login.username")}
            autoComplete="off"
            required
          />
          {passwords ? (
            <input
              type="password"
              value={password}
              onChange={(event) => setPassword(event.target.value)}
              placeholder={t("admin.webPassword")}
              aria-label={t("admin.webPassword")}
              minLength={12}
              autoComplete="new-password"
              required
            />
          ) : (
            <>
              {/* The `sub` in a value of its own, so a password typed
                    before the server's answer can never be sent as one. */}
              <input
                value={subject}
                onChange={(event) => setSubject(event.target.value)}
                placeholder={t("admin.oidcSubjectOptional", {
                  provider: provider ?? "",
                })}
                aria-label={t("admin.oidcSubjectOptional", {
                  provider: provider ?? "",
                })}
                autoComplete="off"
                spellCheck={false}
              />
              <p className="muted">
                <small>
                  {t("admin.passwordsOff", { provider: provider ?? "" })}
                </small>
              </p>
            </>
          )}
          {/* Held until the server has said whether passwords are on, and
                while it has not been able to: the form shown without that
                answer could be the wrong one. */}
          <button type="submit" disabled={userBusy || !methods}>
            {userBusy ? t("admin.creating") : t("admin.create")}
          </button>
          {methodsFailed && !methods ? (
            <p className="error" role="alert">
              {t("admin.methodsError")}{" "}
              <button type="button" onClick={() => void retryMethods()}>
                {t("admin.methodsRetry")}
              </button>
            </p>
          ) : null}
        </form>
        {unlinked.length > 0 ? (
          <p className="muted">
            <small>
              {t(passwords ? "admin.unlinkedBeforeSwitch" : "admin.unlinked", {
                provider: provider ?? "",
                names: unlinked.map((user) => user.username).join(", "),
              })}
            </small>
          </p>
        ) : null}
      </article>
      <div className="stack">
        {users.map((user) => (
          <article className="user-row" key={user.id}>
            <header>
              <div>
                <strong>{user.username}</strong>
                <span className="muted">
                  {t(
                    user.role === "admin"
                      ? "admin.roleAdmin"
                      : "admin.roleUser",
                  )}{" "}
                  ·{" "}
                  {t("admin.accountLibraries", {
                    count: user.folder_ids.length,
                  })}
                </span>
              </div>
              <button
                type="button"
                onClick={() => void toggleUser(user)}
                disabled={user.id === signedInUser?.id}
                title={
                  user.id === signedInUser?.id
                    ? t("admin.currentAccount")
                    : undefined
                }
              >
                {user.disabled ? t("admin.enable") : t("admin.disable")}
              </button>
            </header>
            <CredentialForm user={user} />
            <IdentityLinkPanel user={user} />
            <ApiTokensPanel username={user.username} />
            <AccountRemoval user={user} isSelf={user.id === signedInUser?.id} />
          </article>
        ))}
      </div>
    </section>
  );
}
