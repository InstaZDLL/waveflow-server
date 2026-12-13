// A button that asks twice before it does what cannot be undone.

import { useEffect, useState } from "react";

import { type TranslationKey, useI18n } from "../../state/i18n";

/** How long a decision that cannot be undone waits for its second click. */
const CONFIRM_MS = 4000;

/**
 * A decision that ends something: two clicks, the second within four seconds,
 * as a purge of missing files asks. The button keeps its place, so a second
 * click lands on the same control, and its name always says which decision
 * about which record: armed, it says first what it now shows.
 */
export function Armed({
  label,
  title,
  busy,
  onConfirm,
}: {
  label: TranslationKey;
  title: string;
  busy: boolean;
  onConfirm: () => void;
}) {
  const { t } = useI18n();
  const [armed, setArmed] = useState(false);
  useEffect(() => {
    if (!armed) return;
    const timer = window.setTimeout(() => setArmed(false), CONFIRM_MS);
    return () => window.clearTimeout(timer);
  }, [armed]);
  return (
    <button
      type="button"
      className="danger"
      disabled={busy}
      aria-label={
        armed
          ? `${t("jobs.confirm")} — ${t(label)}: ${title}`
          : `${t(label)}: ${title}`
      }
      onClick={() => {
        if (!armed) {
          setArmed(true);
          return;
        }
        setArmed(false);
        onConfirm();
      }}
    >
      {armed ? t("jobs.confirm") : t(label)}
    </button>
  );
}
