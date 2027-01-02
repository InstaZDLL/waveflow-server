import { type FormEvent, useEffect, useId, useRef, useState } from "react";

import { useI18n } from "../../state/i18n";
import { Icon } from "../layout/icons";

/** As long as the server lets a playlist's name be. */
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
  onClose,
}: {
  /** The name it has. */
  name: string;
  /** Writes the new one; rejects where it was not written. */
  save: (name: string) => Promise<void>;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const titleId = useId();
  const nameId = useId();
  const [value, setValue] = useState(name);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    const node = dialog.current;
    if (node && !node.open) node.showModal();
    // Ready to be typed over, rather than on the button that closes.
    field.current?.select();
  }, []);

  async function submit(event: FormEvent) {
    event.preventDefault();
    const next = value.trim();
    if (!next || busy) return;
    if (next === name) {
      dialog.current?.close();
      return;
    }
    setBusy(true);
    setFailed(false);
    try {
      await save(next);
      dialog.current?.close();
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }

  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: Escape closes a <dialog> natively
    <dialog
      ref={dialog}
      className="folder-picker playlist-picker"
      aria-labelledby={titleId}
      onClose={onClose}
      onClick={(event) => {
        // A click on the backdrop lands on the dialog itself, outside its box.
        const node = dialog.current;
        if (!node || event.target !== node) return;
        const box = node.getBoundingClientRect();
        const inside =
          event.clientX >= box.left &&
          event.clientX <= box.right &&
          event.clientY >= box.top &&
          event.clientY <= box.bottom;
        if (!inside) node.close();
      }}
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
          maxLength={MAX_NAME}
        />
        <button
          type="submit"
          className="action-primary"
          // Not `disabled`, which drops the keyboard's focus.
          aria-disabled={busy || !value.trim()}
        >
          {t("filed.rename")}
        </button>
      </form>
      {failed ? (
        <p className="error" role="alert">
          {t("playlists.renameError")}
        </p>
      ) : null}
    </dialog>
  );
}
