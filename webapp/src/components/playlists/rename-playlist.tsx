import { type FormEvent, useEffect, useId, useRef, useState } from "react";

import { useI18n } from "../../state/i18n";
import { useBackdropClose } from "../layout/backdrop";
import { Icon } from "../layout/icons";

/** As long as the server lets a playlist's name be, in characters. */
const MAX_NAME = 200;

/**
 * Gives a playlist another name: the window "Rename" opens from its menu.
 *
 * A native `<dialog>` opened with `showModal`, as the window that adds to
 * playlists is, and drawn with its styles. A name the server did not take
 * stays in the field, to be tried again.
 */
export function RenamePlaylist({
  name,
  save,
  onLateFailure,
  onClose,
}: {
  /** The name it has. */
  name: string;
  /** Writes the one typed; rejects where it was not written. */
  save: (name: string) => Promise<void>;
  /** Told of a write that failed once the window was closed on it. */
  onLateFailure: () => void;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const backdrop = useBackdropClose();
  const field = useRef<HTMLInputElement>(null);
  const titleId = useId();
  const nameId = useId();
  const tooLongId = useId();
  const [value, setValue] = useState(name);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    const node = dialog.current;
    if (node && !node.open) node.showModal();
    // Ready to be typed over, rather than on the button that closes. Focused
    // by name: `select` alone leaves the focus where it was in Safari.
    field.current?.focus();
    field.current?.select();
  }, []);

  const next = value.trim();
  // Counted as the server counts: `maxLength` counts an emoji as two.
  const tooLong = [...next].length > MAX_NAME;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!next || tooLong || busy) return;
    setBusy(true);
    setFailed(false);
    try {
      await save(next);
      dialog.current?.close();
    } catch {
      if (dialog.current?.open) setFailed(true);
      else onLateFailure();
    } finally {
      setBusy(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="folder-picker playlist-picker"
      aria-labelledby={titleId}
      onClose={onClose}
      {...backdrop}
    >
      <header>
        <h2 id={titleId}>{t("playlists.renameTitle", { name })}</h2>
        <button
          type="button"
          className="properties-close"
          aria-label={t("properties.close")}
          onClick={() => dialog.current?.close()}
        >
          <Icon name="close" />
        </button>
      </header>
      <form
        className="playlist-picker-new"
        onSubmit={(event) => void submit(event)}
      >
        <label htmlFor={nameId}>{t("filed.renameLabel")}</label>
        <input
          ref={field}
          id={nameId}
          value={value}
          onChange={(event) => setValue(event.target.value)}
          // What is being saved is what is shown until it is answered. Not
          // `disabled`, which drops the keyboard's focus.
          readOnly={busy}
          aria-invalid={tooLong}
          aria-describedby={tooLong ? tooLongId : undefined}
        />
        <button
          type="submit"
          className="action-primary"
          aria-disabled={busy || tooLong || !next}
        >
          {t("filed.rename")}
        </button>
      </form>
      {tooLong ? (
        <p className="error" role="alert" id={tooLongId}>
          {t("playlists.nameTooLong", { limit: MAX_NAME })}
        </p>
      ) : null}
      {failed ? (
        <p className="error" role="alert">
          {t("playlists.renameError")}
        </p>
      ) : null}
    </dialog>
  );
}
