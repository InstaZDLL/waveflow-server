// A scan while it runs, wherever one is started from: the overview of Manage
// and the libraries' page.

import { useEffect, useRef, useState } from "react";

import { type ScanJob, watchScan } from "../../api";
import { type TranslationKey, useI18n } from "../../state/i18n";

/**
 * The statuses `scan_job.status` holds. Looked up rather than cast: an unknown
 * key makes `translate` read a property of `undefined` and takes the page down,
 * so a status this table does not know is shown as it came.
 */
const SCAN_STATUS: Record<string, TranslationKey> = {
  queued: "scan.queued",
  running: "scan.running",
  completed: "scan.completed",
  failed: "scan.failed",
};

/**
 * A scan while it runs. The admin screen used to start one and say nothing
 * more; the progress stream has been there all along.
 */
export function ScanProgress({
  scanId,
  onDone,
  onUnreadable,
}: {
  scanId: string;
  /** Called once, when the scan has ended, whichever way. */
  onDone?: () => void;
  /** Called when the scan could not be read at all. */
  onUnreadable?: () => void;
}) {
  const { t } = useI18n();
  const [job, setJob] = useState<ScanJob | null>(null);
  const [lost, setLost] = useState(false);

  useEffect(() => {
    setJob(null);
    setLost(false);
    // The snapshot arrives on the stream itself, so there is nothing to fetch
    // first; a stream that cannot open leaves the panel on its last reading.
    return watchScan(scanId, setJob, () => setLost(true));
  }, [scanId]);

  const ended =
    job !== null && job.status !== "running" && job.status !== "queued";
  // The latest callback, called on the end of the scan and not whenever the
  // caller draws itself again with a new function.
  const announce = useRef(onDone);
  announce.current = onDone;
  useEffect(() => {
    if (ended) announce.current?.();
  }, [ended]);
  const unreadable = job === null && lost;
  const giveUp = useRef(onUnreadable);
  giveUp.current = onUnreadable;
  useEffect(() => {
    if (unreadable) giveUp.current?.();
  }, [unreadable]);

  // A stream that cannot open has to say so: without this the panel waited on
  // a first reading that was never coming, for as long as the page stayed up.
  if (unreadable) {
    return (
      <p className="error" role="alert">
        {t("scan.lost")}
      </p>
    );
  }
  if (!job) return <p className="muted">{t("scan.connecting")}</p>;
  const share = job.total_files > 0 ? job.processed_files / job.total_files : 0;
  return (
    <div className="scan-progress">
      <div className="scan-line">
        <strong>
          {SCAN_STATUS[job.status] ? t(SCAN_STATUS[job.status]) : job.status}
        </strong>
        <span className="muted">
          {t("scan.counted", {
            processed: job.processed_files,
            total: job.total_files,
          })}
        </span>
      </div>
      <progress
        max={job.total_files || 1}
        value={job.processed_files}
        aria-label={t("scan.progress")}
      >
        {Math.round(share * 100)}%
      </progress>
      <p className="muted scan-tally">
        {t("scan.tally", {
          added: job.added,
          updated: job.updated,
          moved: job.moved,
          skipped: job.skipped,
          errors: job.errors,
        })}
      </p>
      {/* What the walk left out (RFC-021): only when there is something to
          say, since most libraries have neither. */}
      {job.excluded > 0 || job.skipped_links > 0 ? (
        <p className="muted scan-tally">
          {t("scan.leftOut", {
            excluded: job.excluded,
            links: job.skipped_links,
          })}
        </p>
      ) : null}
      {/* The path is the only thing here that moves fast enough to read as
          liveness, and it is what tells a long scan from a stuck one. */}
      {!ended && job.current_path ? (
        <p className="muted scan-path">{job.current_path}</p>
      ) : null}
      {job.message ? <p className="error">{job.message}</p> : null}
    </div>
  );
}
