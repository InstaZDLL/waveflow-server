import { useEffect, useId, useRef, useState } from "react";

import { type FiledFromDisk, fileByDiskFolders } from "../../../api";
import { useI18n } from "../../../state/i18n";

type Translate = ReturnType<typeof useI18n>["t"];

/**
 * What a run did, in one sentence per fact that is not zero: the folders and
 * tracks it filed, then what stayed in To sort and why.
 */
export function fromDiskSummary(t: Translate, outcome: FiledFromDisk) {
  const said = [
    t("fromDisk.filed", { count: outcome.tracks_filed }),
    t("fromDisk.created", { count: outcome.folders_created }),
  ];
  if (outcome.left_at_root)
    said.push(t("fromDisk.leftAtRoot", { count: outcome.left_at_root }));
  if (outcome.left_excluded)
    said.push(t("fromDisk.leftExcluded", { count: outcome.left_excluded }));
  if (outcome.left_by_limit)
    said.push(t("fromDisk.leftByLimit", { count: outcome.left_by_limit }));
  return said.join(" ");
}

/**
 * "File by disk folders" (#496): a button that asks first, in a native
 * `<dialog>` like the folder picker, then files To sort into folders that
 * mirror the disk. The page runs the write, so its notice reports the outcome
 * and its queries are re-read, as for any other filing.
 */
export function FileFromDisk({
  libraryId,
  attempt,
}: {
  libraryId: string;
  attempt: (write: () => Promise<string>) => Promise<boolean>;
}) {
  const { t } = useI18n();
  const [asking, setAsking] = useState(false);

  return (
    <>
      <button type="button" onClick={() => setAsking(true)}>
        {t("fromDisk.action")}
      </button>
      {asking ? (
        <Confirm
          onConfirm={() =>
            attempt(async () =>
              fromDiskSummary(t, await fileByDiskFolders(libraryId)),
            )
          }
          onClosed={() => setAsking(false)}
        />
      ) : null}
    </>
  );
}

/**
 * Closed through the dialog itself, whichever way it ends — Cancel, Escape,
 * or the run done — so the browser hands focus back to the button that
 * opened it; unmounted only once it has closed. While the run is under way,
 * Escape is held: the page would otherwise report an outcome nobody waited
 * for.
 */
function Confirm({
  onConfirm,
  onClosed,
}: {
  onConfirm: () => Promise<unknown>;
  onClosed: () => void;
}) {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const node = dialog.current;
    if (node && !node.open) node.showModal();
  }, []);

  async function confirm() {
    setBusy(true);
    await onConfirm();
    dialog.current?.close();
  }

  return (
    <dialog
      ref={dialog}
      className="disk-filing"
      aria-labelledby={titleId}
      onCancel={(event) => {
        if (busy) event.preventDefault();
      }}
      onClose={onClosed}
    >
      <h2 id={titleId}>{t("fromDisk.action")}</h2>
      <p>{t("fromDisk.explain")}</p>
      <ul>
        <li>{t("fromDisk.noFile")}</li>
        <li>{t("fromDisk.kept")}</li>
        <li>{t("fromDisk.again")}</li>
      </ul>
      <div className="disk-filing-actions">
        <button
          type="button"
          disabled={busy}
          onClick={() => dialog.current?.close()}
        >
          {t("filed.cancel")}
        </button>
        <button
          type="button"
          className="action-primary"
          disabled={busy}
          onClick={() => void confirm()}
        >
          {busy ? t("fromDisk.running") : t("fromDisk.confirm")}
        </button>
      </div>
    </dialog>
  );
}
