// Acquisition: live transfer curves, the approval queue, and the gaps —
// releases people asked for that no indexer could supply. The sidecar samples
// its own transfers every two seconds; this panel only reads the series.

import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";

import {
  type AcquireRequest,
  type AcquisitionQuality,
  approveAcquisitionRequest,
  getAcquisitionQuality,
  getAcquisitionRequests,
  getAcquisitionStats,
  refuseAcquisitionRequest,
  type StatSample,
  type StatsRange,
  setAcquisitionQuality,
} from "../../../api";
import { type TranslationKey, useI18n } from "../../../state/i18n";

const PENDING = "pending";
const NOT_FOUND = "notfound";
const RANGES: StatsRange[] = ["5m", "30m", "1h", "6h", "24h"];
const QUALITIES: AcquisitionQuality[] = [
  "source",
  "flac",
  "mp3-320",
  "opus-160",
];

/** Bytes as a short, human figure. */
function formatBytes(bytes: number): string {
  const units = ["B", "KiB", "MiB", "GiB", "TiB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(value >= 10 || unit === 0 ? 0 : 1)} ${units[unit]}`;
}

function formatSpeed(bytesPerSecond: number): string {
  return `${formatBytes(bytesPerSecond)}/s`;
}

/**
 * Two series over the last hour, drawn as one small chart. The y axis is
 * scaled to whichever of download and upload was faster, so both keep their
 * true proportion to each other.
 */
function TransferChart({ history }: { history: StatSample[] }) {
  const { t } = useI18n();
  if (history.length < 2) {
    return <p className="muted">{t("admin.acqNoSamples")}</p>;
  }
  const width = 720;
  const height = 140;
  const peak = Math.max(
    1,
    ...history.map((sample) => Math.max(sample.down_bps, sample.up_bps)),
  );
  const last = history[history.length - 1];
  const point = (value: number, index: number) => {
    const x = (index / (history.length - 1)) * width;
    const y = height - (value / peak) * height;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  };
  const line = (pick: (sample: StatSample) => number) =>
    history.map((sample, index) => point(pick(sample), index)).join(" ");
  return (
    <figure className="acq-chart">
      <svg
        viewBox={`0 0 ${width} ${height}`}
        role="img"
        aria-label={t("admin.acqLastHour")}
        preserveAspectRatio="none"
      >
        <title>{t("admin.acqLastHour")}</title>
        <polyline
          className="acq-line acq-line-down"
          points={line((sample) => sample.down_bps)}
        />
        <polyline
          className="acq-line acq-line-up"
          points={line((sample) => sample.up_bps)}
        />
      </svg>
      <figcaption>
        <span className="acq-key acq-key-down">
          {t("admin.acqDown")} · {formatSpeed(last.down_bps)}
        </span>
        <span className="acq-key acq-key-up">
          {t("admin.acqUp")} · {formatSpeed(last.up_bps)}
        </span>
        <span className="muted">
          {t("admin.acqPeak", { speed: formatSpeed(peak) })}
        </span>
      </figcaption>
      <div className="acq-axis" aria-hidden="true">
        <span>
          {new Date(history[0].t).toLocaleTimeString([], {
            hour: "2-digit",
            minute: "2-digit",
          })}
        </span>
        <span>
          {new Date(last.t).toLocaleTimeString([], {
            hour: "2-digit",
            minute: "2-digit",
          })}
        </span>
      </div>
    </figure>
  );
}

function statusLabel(
  status: string,
):
  | "admin.acqAcquiring"
  | "admin.acqPending"
  | "admin.acqApproved"
  | "admin.acqRefused"
  | "admin.acqNotFound" {
  switch (status) {
    case "acquiring":
      return "admin.acqAcquiring";
    case "approved":
      return "admin.acqApproved";
    case "refused":
      return "admin.acqRefused";
    case NOT_FOUND:
      return "admin.acqNotFound";
    default:
      return "admin.acqPending";
  }
}

function RequestRow({
  request,
  busy,
  onApprove,
  onRefuse,
}: {
  request: AcquireRequest;
  busy: boolean;
  onApprove: () => void;
  onRefuse: () => void;
}) {
  const { t } = useI18n();
  const pending = request.status === PENDING;
  const year = request.year ? ` (${request.year})` : "";
  return (
    <li className={`acq-request status-${request.status}`}>
      <div className="acq-request-text">
        <strong>
          {request.artist} — {request.title}
          {year}
        </strong>
        <span className="muted">
          {request.user
            ? t("admin.acqRequestedBy", { user: request.user })
            : t("admin.acqRequestedBy", {
                user: t("admin.acqUnknownUser"),
              })}
        </span>
      </div>
      {pending ? (
        <div className="acq-actions">
          <button type="button" disabled={busy} onClick={onApprove}>
            {t("admin.acqApprove")}
          </button>
          <button type="button" disabled={busy} onClick={onRefuse}>
            {t("admin.acqRefuse")}
          </button>
        </div>
      ) : (
        <span className={`acq-status status-${request.status}`}>
          {t(statusLabel(request.status))}
        </span>
      )}
    </li>
  );
}

export function AcquisitionPanel() {
  const { t } = useI18n();
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState(false);
  const [range, setRange] = useState<StatsRange>("1h");

  const stats = useQuery({
    queryKey: ["acquisition", "stats", range],
    queryFn: () => getAcquisitionStats(range),
    refetchInterval: 2000,
    // Keep the last curve while the next poll is in flight, and through a
    // failed poll: one dropped request must not blank the dashboard.
    placeholderData: keepPreviousData,
  });
  const requests = useQuery({
    queryKey: ["acquisition", "requests"],
    queryFn: getAcquisitionRequests,
    refetchInterval: 2000,
    placeholderData: keepPreviousData,
  });
  const quality = useQuery({
    queryKey: ["acquisition", "quality"],
    queryFn: getAcquisitionQuality,
    staleTime: 30_000,
  });
  const [qualityBusy, setQualityBusy] = useState(false);

  async function chooseQuality(value: AcquisitionQuality) {
    setQualityBusy(true);
    await setAcquisitionQuality(value);
    await quality.refetch();
    setQualityBusy(false);
  }

  const history = stats.data ?? [];
  const all = requests.data ?? [];
  const latest = history.length > 0 ? history[history.length - 1] : null;
  const pending = all.filter((request) => request.status === PENDING);
  const gaps = all.filter((request) => request.status === NOT_FOUND);
  const decided = all.filter((request) => request.status !== PENDING);

  async function approve(id: string) {
    setBusyId(id);
    setError(false);
    const status = await approveAcquisitionRequest(id);
    if (status === null) setError(true);
    await requests.refetch();
    setBusyId(null);
  }

  async function refuse(id: string) {
    setBusyId(id);
    setError(false);
    const ok = await refuseAcquisitionRequest(id);
    if (!ok) setError(true);
    await requests.refetch();
    setBusyId(null);
  }

  return (
    <article className="admin-panel acquisition-panel">
      <h3>{t("admin.acquisition")}</h3>
      <p className="muted">{t("admin.acquisitionDetail")}</p>

      <div className="acq-totals">
        <div>
          <span className="muted">{t("admin.acqDownloaded")}</span>
          <strong>{formatBytes(latest?.down_bytes ?? 0)}</strong>
        </div>
        <div>
          <span className="muted">{t("admin.acqUploaded")}</span>
          <strong>{formatBytes(latest?.up_bytes ?? 0)}</strong>
        </div>
        <div>
          <span className="muted">{t("admin.acqActive")}</span>
          <strong>{latest?.active ?? 0}</strong>
        </div>
        <div>
          <span className="muted">{t("admin.acqQueued")}</span>
          <strong>{latest?.queued ?? 0}</strong>
        </div>
      </div>

      <fieldset className="acq-ranges" aria-label={t("admin.acqRange")}>
        {RANGES.map((value) => (
          <button
            key={value}
            type="button"
            className={value === range ? "is-active" : undefined}
            aria-pressed={value === range}
            onClick={() => setRange(value)}
          >
            {value}
          </button>
        ))}
      </fieldset>

      {history.length < 2 && stats.isError ? (
        <p className="muted acq-reconnecting" role="status">
          {t("admin.acqReconnecting")}
        </p>
      ) : (
        <>
          <TransferChart history={history} />
          {stats.isError ? (
            <p className="muted acq-reconnecting" role="status">
              {t("admin.acqReconnecting")}
            </p>
          ) : null}
        </>
      )}

      {error ? (
        <p className="error" role="alert">
          {t("admin.acqActionError")}
        </p>
      ) : null}

      <div className="acq-quality">
        <span className="muted">{t("admin.acqQuality")}</span>
        {quality.data?.locked ? (
          <strong>
            {t(`quality.${quality.data.active}` as TranslationKey)}
          </strong>
        ) : (
          <select
            aria-label={t("admin.acqQuality")}
            value={quality.data?.active ?? "source"}
            disabled={qualityBusy || !quality.data}
            onChange={(event) =>
              void chooseQuality(event.target.value as AcquisitionQuality)
            }
          >
            {(quality.data?.profiles ?? QUALITIES).map((value) => (
              <option key={value} value={value}>
                {t(`quality.${value}` as TranslationKey)}
              </option>
            ))}
          </select>
        )}
        <small className="muted">
          {quality.data?.locked
            ? t("admin.acqQualityLocked", {
                quality: t(`quality.${quality.data.active}` as TranslationKey),
              })
            : t("admin.acqQualityHint")}
        </small>
      </div>

      <h4>{t("admin.acqRequests")}</h4>
      {pending.length === 0 ? (
        <p className="muted">{t("admin.acqNoRequests")}</p>
      ) : (
        <ul className="acq-requests">
          {pending.map((request) => (
            <RequestRow
              key={request.id}
              request={request}
              busy={busyId === request.id}
              onApprove={() => void approve(request.id)}
              onRefuse={() => void refuse(request.id)}
            />
          ))}
        </ul>
      )}

      {decided.length > 0 ? (
        <details className="acq-decided">
          <summary>{t("admin.acqDecided")}</summary>
          <ul className="acq-requests">
            {decided.slice(0, 20).map((request) => (
              <RequestRow
                key={request.id}
                request={request}
                busy={false}
                onApprove={() => {}}
                onRefuse={() => {}}
              />
            ))}
          </ul>
        </details>
      ) : null}

      <h4>{t("admin.acqGaps")}</h4>
      {gaps.length === 0 ? (
        <p className="muted">{t("admin.acqNoGaps")}</p>
      ) : (
        <ul className="acq-requests">
          {gaps.map((request) => (
            <RequestRow
              key={request.id}
              request={request}
              busy={false}
              onApprove={() => {}}
              onRefuse={() => {}}
            />
          ))}
        </ul>
      )}
    </article>
  );
}
