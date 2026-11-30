// Deleting an account from administration: one button, then a confirmation
// that says what goes with it, since nothing brings it back.

import { useState } from "react";

import { ApiError, deleteUser, type User } from "../../../api";
import { administrationQuery } from "../../../api/queries";
import { useReload } from "../../../components/layout/page-shell";
import { useI18n } from "../../../state/i18n";

/**
 * The last row of an account's card. Not offered for the account signed in
 * here: the server refuses it, and an administrator who deleted themself
 * would be locked out of the page they are on.
 */
export function AccountRemoval({
  user,
  isSelf,
}: {
  user: User;
  isSelf: boolean;
}) {
  const { t } = useI18n();
  const reload = useReload(administrationQuery().queryKey);
  const [arming, setArming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);

  if (isSelf) return null;

  async function remove() {
    setFailed(null);
    setBusy(true);
    try {
      await deleteUser(user.username);
      // The card goes once the list is read again. Should that read fail, the
      // card is left as it was rather than waiting for ever.
      setArming(false);
      reload();
    } catch (failure) {
      const status = failure instanceof ApiError ? failure.status : 0;
      setFailed(
        status === 409
          ? t("admin.accountDeleteOwnsLibrary")
          : t("admin.accountDeleteError"),
      );
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="account-removal">
      {arming ? (
        <>
          <p className="notice">
            {t("admin.accountDeleteWarning", { username: user.username })}
          </p>
          <div className="actions">
            <button
              type="button"
              className="danger"
              disabled={busy}
              onClick={() => void remove()}
            >
              {t("admin.accountDeleteConfirm", { username: user.username })}
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => {
                setArming(false);
                setFailed(null);
              }}
            >
              {t("common.cancel")}
            </button>
          </div>
        </>
      ) : (
        <button
          type="button"
          className="danger"
          onClick={() => setArming(true)}
        >
          {t("admin.accountDelete")}
        </button>
      )}
      {failed ? (
        <p className="error" role="alert">
          {failed}
        </p>
      ) : null}
    </div>
  );
}
