import { useEffect, useRef, useState } from "react";

import { formatDuration } from "../../api";
import {
  type AcquisitionResult,
  acquisitionCoverUrl,
  getAcquisitionRelease,
  type ReleaseDetail,
  type RequestStatus,
  requestAcquisition,
} from "../../api/acquisition";
import { useI18n } from "../../state/i18n";
import { Icon } from "../layout/icons";

type Outcome = RequestStatus | "busy" | "idle";

/**
 * A MusicBrainz release group opened from a search card: its sleeve, metadata
 * and tracklist, and the same Request action the card offers. A native
 * `<dialog>` for the focus trap and Escape, as the app's other dialogs are.
 */
export function ReleaseDialog({
  result,
  query,
  status,
  onStatus,
  onClose,
}: {
  result: AcquisitionResult;
  query: string;
  status: Outcome;
  onStatus: (status: RequestStatus) => void;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const frame = useRef<HTMLDialogElement | null>(null);
  const [detail, setDetail] = useState<ReleaseDetail | null>(null);
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    const dialog = frame.current;
    if (dialog && !dialog.open) dialog.showModal();
  }, []);

  useEffect(() => {
    let cancelled = false;
    setDetail(null);
    setFailed(false);
    getAcquisitionRelease(result.mbid).then((value) => {
      if (cancelled) return;
      if (value) setDetail(value);
      else setFailed(true);
    });
    return () => {
      cancelled = true;
    };
  }, [result.mbid]);

  function close() {
    if (frame.current?.open) frame.current.close();
  }

  async function request() {
    setBusy(true);
    const next = await requestAcquisition(result, query);
    setBusy(false);
    onStatus(next);
  }

  const meta = [result.artist, result.year, result.kind]
    .filter((part) => part !== null && part !== "")
    .join(" · ");
  const tracks = detail?.tracks ?? [];
  const outcome: Outcome = busy ? "busy" : status;
  const label =
    outcome === "acquired"
      ? t("acquisition.requested")
      : outcome === "acquiring"
        ? t("acquisition.searching")
        : outcome === "approved"
          ? t("acquisition.approved")
          : outcome === "pending"
            ? t("acquisition.pending")
            : outcome === "refused"
              ? t("acquisition.refused")
              : outcome === "notfound"
                ? t("acquisition.notFound")
                : outcome === "unauthorized"
                  ? t("acquisition.signIn")
                  : outcome === "failed"
                    ? t("acquisition.failed")
                    : t("acquisition.request");
  const done =
    outcome === "acquired" ||
    outcome === "acquiring" ||
    outcome === "approved" ||
    outcome === "pending" ||
    outcome === "refused" ||
    outcome === "unauthorized";

  return (
    <dialog
      ref={frame}
      className="release-dialog"
      onClose={onClose}
      onClick={(event) => {
        if (event.target === frame.current) close();
      }}
      onKeyDown={(event) => {
        if (event.key === "Escape") close();
      }}
    >
      <header>
        <h2>{result.title}</h2>
        <button
          type="button"
          className="dialog-close"
          aria-label={t("acquisition.close")}
          onClick={close}
        >
          <Icon name="close" size={18} />
        </button>
      </header>

      <div className="release-head">
        <img
          className="cover"
          src={acquisitionCoverUrl(result.mbid)}
          alt=""
          onError={(event) => {
            event.currentTarget.style.visibility = "hidden";
          }}
        />
        <div className="release-head-text">
          <p className="muted">{meta}</p>
          <button
            type="button"
            className="request-release"
            disabled={outcome === "busy" || done}
            onClick={() => void request()}
          >
            <Icon name="download" size={16} />
            <span>{outcome === "busy" ? "…" : label}</span>
          </button>
        </div>
      </div>

      <h3>{t("acquisition.tracklist")}</h3>
      {!detail && !failed ? (
        <p className="muted">{t("acquisition.loadingTracks")}</p>
      ) : null}
      {failed || (detail && tracks.length === 0) ? (
        <p className="muted">{t("acquisition.noTracks")}</p>
      ) : null}
      {tracks.length > 0 ? (
        <ol className="release-tracks">
          {tracks.map((track) => (
            <li key={`${track.position}-${track.title}`}>
              <span>
                {track.position}. {track.title}
              </span>
              <span className="muted">
                {track.length_ms === null
                  ? ""
                  : formatDuration(track.length_ms)}
              </span>
            </li>
          ))}
        </ol>
      ) : null}
    </dialog>
  );
}
