// Acquisition: the approval queue, the gaps, and what became of each request.
// The server owns the queue; the worker is only its implementation.

import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";

import {
  ACQUISITION_QUALITIES,
  type AcquisitionQuality,
  type AcquisitionQualityState,
  type AcquisitionRequestItem,
  approveAcquisitionRequest,
  getAcquisitionQuality,
  getAcquisitionRequests,
  refuseAcquisitionRequest,
} from "../../../api";
import { type TranslationKey, useI18n } from "../../../state/i18n";

const PENDING = "pending";
const NOT_FOUND = "not_found";
const FAILED = "failed";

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

function statusLabel(status: string): TranslationKey {
  switch (status) {
    case "pending":
      return "admin.acqPending";
    case "approved":
      return "admin.acqApproved";
    case "acquiring":
      return "admin.acqAcquiring";
    case "importing":
      return "admin.acqAcquiring";
    case "completed":
      return "admin.acqApproved";
    case "refused":
      return "admin.acqRefused";
    case "cancelled":
      return "admin.acqRefused";
    case NOT_FOUND:
      return "admin.acqNotFound";
    default:
      return "admin.acqPending";
  }
}

function progress(request: AcquisitionRequestItem): string | null {
  if (request.total_bytes === null) return null;
  return `${formatBytes(request.progress_bytes ?? 0)} / ${formatBytes(request.total_bytes)}`;
}

function RequestRow({
  request,
  quality,
  busy,
  onApprove,
  onRefuse,
}: {
  request: AcquisitionRequestItem;
  quality: AcquisitionQualityState | undefined;
  busy: boolean;
  onApprove: (quality: AcquisitionQuality) => void;
  onRefuse: () => void;
}) {
  const { t } = useI18n();
  const [chosen, setChosen] = useState<AcquisitionQuality>(
    request.requested_quality,
  );
  const pending = request.status === PENDING;
  const locked = quality?.quality_locked ?? false;
  const year = request.year ? ` (${request.year})` : "";
  const detail = progress(request);
  return (
    <li className={`acq-request status-${request.status}`}>
      <div className="acq-request-text">
        <strong>
          {request.artist} — {request.title}
          {year}
        </strong>
        <span className="muted">
          {t("admin.acqRequestedBy", { user: request.requested_by })} ·{" "}
          {request.library_name}
        </span>
        {detail ? <span className="muted">{detail}</span> : null}
        {request.error_code ? (
          <span className="muted">{request.error_code}</span>
        ) : null}
      </div>
      <span className={`acq-status status-${request.status}`}>
        {t(statusLabel(request.status))}
      </span>
      {pending ? (
        <div className="acq-actions">
          {!locked ? (
            <select
              aria-label={t("admin.acqQuality")}
              value={chosen}
              disabled={busy}
              onChange={(event) =>
                setChosen(event.target.value as AcquisitionQuality)
              }
            >
              {ACQUISITION_QUALITIES.map((value) => (
                <option key={value} value={value}>
                  {t(`quality.${value}` as TranslationKey)}
                </option>
              ))}
            </select>
          ) : null}
          <button
            type="button"
            disabled={busy}
            onClick={() =>
              onApprove(
                locked ? (quality?.default_quality ?? "source") : chosen,
              )
            }
          >
            {t("admin.acqApprove")}
          </button>
          <button type="button" disabled={busy} onClick={onRefuse}>
            {t("admin.acqRefuse")}
          </button>
        </div>
      ) : null}
    </li>
  );
}

export function AcquisitionPanel() {
  const { t } = useI18n();
  const [busyId, setBusyId] = useState<string | null>(null);
  const [error, setError] = useState(false);

  const requests = useQuery({
    queryKey: ["acquisition", "requests", "admin"],
    queryFn: () => getAcquisitionRequests({ all: true, limit: 100 }),
    refetchInterval: 2000,
    placeholderData: keepPreviousData,
  });
  const quality = useQuery({
    queryKey: ["acquisition", "quality"],
    queryFn: getAcquisitionQuality,
    staleTime: 30_000,
  });

  const all = requests.data?.requests ?? [];
  const pending = all.filter((request) => request.status === PENDING);
  const gaps = all.filter(
    (request) => request.status === NOT_FOUND || request.status === FAILED,
  );
  const decided = all.filter(
    (request) =>
      request.status !== PENDING &&
      request.status !== NOT_FOUND &&
      request.status !== FAILED,
  );

  async function approve(id: string, chosen: AcquisitionQuality) {
    setBusyId(id);
    setError(false);
    const status = await approveAcquisitionRequest(id, chosen);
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

      {error ? (
        <p className="error" role="alert">
          {t("admin.acqActionError")}
        </p>
      ) : null}
      {requests.isError ? (
        <p className="muted acq-reconnecting" role="status">
          {t("admin.acqReconnecting")}
        </p>
      ) : null}

      <h4>{t("admin.acqRequests")}</h4>
      {pending.length === 0 ? (
        <p className="muted">{t("admin.acqNoRequests")}</p>
      ) : (
        <ul className="acq-requests">
          {pending.map((request) => (
            <RequestRow
              key={request.id}
              request={request}
              quality={quality.data ?? undefined}
              busy={busyId === request.id}
              onApprove={(chosen) => void approve(request.id, chosen)}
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
                quality={quality.data ?? undefined}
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
              quality={quality.data ?? undefined}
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
