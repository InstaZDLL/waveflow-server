import { useQuery } from "@tanstack/react-query";
import { useEffect, useId, useRef } from "react";

import { getReceivedFileRemoval, type TrackVersion } from "../../../api";
import { useI18n } from "../../../state/i18n";

/**
 * The confirmation of a received file's deletion (RFC-036 decision 8).
 *
 * What the deletion would take is read before it is asked, and said in so
 * many words: the favourites, ratings and playlist entries set on this
 * version go with it, over every account, and are not carried to the
 * version that stays. What stands in the way is said too. An expired upload
 * does not close the button: the deletion clears it first, and alone decides.
 *
 * A native `<dialog>` opened with `showModal`, as Properties is.
 */
export function RemovalDialog({
  version,
  busy,
  onConfirm,
  onClose,
}: {
  version: TrackVersion;
  busy: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const { t, locale } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  // Read each time the dialog opens: the counts are what is true now.
  const { data, error } = useQuery({
    queryKey: ["received-file-removal", version.id],
    queryFn: () => getReceivedFileRemoval(version.id),
    staleTime: 0,
    gcTime: 0,
  });

  useEffect(() => {
    const node = dialog.current;
    // What had the focus when the dialog opened. `close()` hands it back on
    // its own; a dialog taken away while open does not, and the answer to a
    // deletion takes this one away.
    const opener = document.activeElement;
    if (node && !node.open) node.showModal();
    return () => {
      queueMicrotask(() => {
        if (node?.isConnected) return;
        if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
      });
    };
  }, []);

  // Only what is set on the version, each count in its own number.
  const taken = data
    ? [
        t("duplicates.cost.favorites", { count: data.favorites }),
        t("duplicates.cost.ratings", { count: data.ratings }),
        t("duplicates.cost.playlists", { count: data.playlist_entries }),
      ].filter(
        (_, index) =>
          [data.favorites, data.ratings, data.playlist_entries][index] !== 0,
      )
    : [];
  const nothing = data !== undefined && taken.length === 0;
  // What the server would refuse for, as things are.
  const blocked = data
    ? data.last_version
      ? t("duplicates.blocked.last")
      : data.upload_sessions > 0
        ? t("duplicates.blocked.upload")
        : data.publishing
          ? t("duplicates.blocked.publishing")
          : null
    : null;

  return (
    <dialog
      ref={dialog}
      className="track-properties removal-dialog"
      aria-labelledby={titleId}
      onClose={onClose}
    >
      <header>
        <div>
          <span className="eyebrow">{version.title}</span>
          <h2 id={titleId}>{t("duplicates.confirmTitle")}</h2>
          <p className="muted version-path">{version.relative_path}</p>
        </div>
      </header>
      <p>{t("duplicates.confirmBody")}</p>
      {error ? (
        <p className="error" role="alert">
          {t("duplicates.previewFailed")}
        </p>
      ) : data ? (
        <>
          <p>
            {nothing
              ? t("duplicates.costNone")
              : t("duplicates.cost", {
                  list: new Intl.ListFormat(locale, {
                    style: "long",
                    type: "conjunction",
                  }).format(taken),
                })}
          </p>
          {blocked ? (
            <p className="error" role="alert">
              {blocked}
            </p>
          ) : data.expired_upload_sessions > 0 ? (
            <p className="muted">{t("duplicates.blocked.expired")}</p>
          ) : null}
        </>
      ) : (
        <p className="muted">{t("common.loading")}</p>
      )}
      <div className="actions">
        <button type="button" onClick={() => dialog.current?.close()}>
          {t("common.cancel")}
        </button>
        <button
          type="button"
          className="danger"
          // Not before the counts were read, and not for what the server
          // would refuse.
          disabled={busy || data === undefined || blocked !== null}
          onClick={onConfirm}
        >
          {t("duplicates.confirm")}
        </button>
      </div>
    </dialog>
  );
}
