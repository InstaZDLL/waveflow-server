// Asking a library for a record it does not have (RFC-033): the record, a
// note for whoever decides, and the request itself.

import { useEffect, useId, useRef, useState } from "react";

import { ApiError, REQUEST_NOTE_MAX, requestRecord } from "../../api";
import type { CatalogueRecord } from "../../lib/catalogue-records";
import { type TranslationKey, useI18n } from "../../state/i18n";

/** What the server said when a request was not taken. */
function refusal(cause: unknown): TranslationKey {
  if (!(cause instanceof ApiError)) return "requests.error.failed";
  // The library turned the kind off since this screen read what it offers.
  if (cause.code === "job_kind_off") return "requests.error.off";
  if (cause.code === "request_limit_reached") return "requests.error.limit";
  // The member's own request for this record already stands: made from
  // another screen, or a moment ago.
  if (cause.status === 409) return "requests.error.already";
  return "requests.error.failed";
}

/**
 * How long a request is waited for. The dialog cannot be left while one is
 * on its way, so the wait has an end whatever the request is doing, a
 * session being renewed included: past it the request is given up. The
 * server may have taken it all the same, so the dialog says that it does
 * not know, and the lists are read again.
 */
const REQUEST_WAIT_MS = 30_000;

/** What tells a record from another of the same name, on one line. */
export function recordLine(record: CatalogueRecord): string {
  return [record.artist, record.year, ...record.kinds]
    .filter(Boolean)
    .join(" · ");
}

/**
 * The dialog a card's "Request" opens. A native `<dialog>` for the focus trap
 * and Escape, as the app's other dialogs are. The request names the record
 * and never an edition: that is chosen by whoever approves it.
 */
export function RequestDialog({
  libraryId,
  record,
  onAsked,
  onClose,
}: {
  libraryId: string;
  record: CatalogueRecord;
  /**
   * The request was taken, was found to stand already, or was not answered
   * in time: the lists that show it are read again.
   */
  onAsked: () => void;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const noteId = useId();
  const hintId = useId();
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  // The same, as `close` must know it before the next drawing: the request
  // has answered by the time the dialog it closes says so.
  const sending = useRef(false);
  const [problem, setProblem] = useState<TranslationKey | null>(null);

  useEffect(() => {
    const node = dialog.current;
    if (node && !node.open) node.showModal();
  }, []);

  async function ask() {
    sending.current = true;
    setBusy(true);
    setProblem(null);
    const wait = new AbortController();
    let waited = 0;
    const gaveUp = new Promise<never>((_, reject) => {
      waited = window.setTimeout(() => {
        wait.abort();
        reject(new Error("no answer"));
      }, REQUEST_WAIT_MS);
    });
    try {
      await Promise.race([
        requestRecord(
          {
            libraryId,
            releaseGroup: record.releaseGroup,
            title: record.title,
            artist: record.artist,
            note: note.trim(),
          },
          wait.signal,
        ),
        gaveUp,
      ]);
      onAsked();
      sending.current = false;
      dialog.current?.close();
    } catch (cause) {
      // The wait ended: whether the server took the request is not known.
      const said = wait.signal.aborted
        ? "requests.error.unanswered"
        : refusal(cause);
      setProblem(said);
      // Already asked, or perhaps taken: the list that says so is read
      // again under the dialog.
      if (
        said === "requests.error.already" ||
        said === "requests.error.unanswered"
      ) {
        onAsked();
      }
    } finally {
      window.clearTimeout(waited);
      sending.current = false;
      setBusy(false);
    }
  }

  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: Escape closes a <dialog> natively
    <dialog
      ref={dialog}
      className="folder-picker request-dialog"
      aria-labelledby={titleId}
      aria-busy={busy}
      // While the request is on its way the dialog stays: closed, it would
      // look given up though the server may take it, and a refusal would
      // have nowhere to be said. Escape, the backdrop and Cancel wait. A
      // browser lets Escape be refused once and closes at the next whatever
      // is answered: the dialog is opened again then.
      onClose={() => {
        if (sending.current) dialog.current?.showModal();
        else onClose();
      }}
      onCancel={(event) => {
        if (busy) event.preventDefault();
      }}
      onClick={(event) => {
        // A click on the backdrop lands on the dialog itself, outside its box.
        const node = dialog.current;
        if (busy || !node || event.target !== node) return;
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
        <h2 id={titleId}>
          {t("requests.dialogTitle", { title: record.title })}
        </h2>
        <p className="muted">{recordLine(record)}</p>
      </header>
      <div className="request-note">
        <label htmlFor={noteId}>{t("requests.note")}</label>
        <textarea
          id={noteId}
          value={note}
          rows={3}
          maxLength={REQUEST_NOTE_MAX}
          aria-describedby={hintId}
          readOnly={busy}
          onChange={(event) => setNote(event.target.value)}
        />
        <small id={hintId} className="muted">
          {t("requests.noteHint")}
        </small>
      </div>
      {problem ? (
        <p className="error" role="alert">
          {t(problem)}
        </p>
      ) : null}
      <div className="actions">
        <button type="button" disabled={busy} onClick={() => void ask()}>
          {t("requests.send")}
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => dialog.current?.close()}
        >
          {t("common.cancel")}
        </button>
      </div>
    </dialog>
  );
}
