// Maintenance › Requests › one job: what is asked for, by whom, where it
// stands, and what its library's owners and managers can decide about it.

import { useEffect, useState } from "react";

import type { Job } from "../../../api";
import { type TranslationKey, useI18n } from "../../../state/i18n";
import {
  BLOCKED_LABEL,
  blocked,
  ERROR_LABEL,
  jobGroup,
  jobSubject,
  PHASE_LABEL,
  progressOf,
  STATE_LABEL,
  stateTone,
} from "./job-text";

/** How long a decision that cannot be undone waits for its second click. */
const CONFIRM_MS = 4000;

/** The decisions a row can ask for. */
export type Decision = "approve" | "refuse" | "cancel" | "retry" | "abandon";

export function JobRow({
  job,
  busy,
  onDecide,
}: {
  job: Job;
  busy: boolean;
  onDecide: (decision: Decision) => void;
}) {
  const { t, locale } = useI18n();
  const subject = jobSubject(job);
  const group = jobGroup(job);
  const stopped = blocked(job);
  const when = new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    timeStyle: "short",
  });
  const names = job.requests.map(
    (request) => request.username ?? t("jobs.someone"),
  );
  const progress = progressOf(job);
  const phase = job.phase ? PHASE_LABEL[job.phase] : undefined;
  const stateLabel = STATE_LABEL[job.state];
  const blockedLabel = job.publication_blocked
    ? BLOCKED_LABEL[job.publication_blocked]
    : undefined;
  const errorLabel = job.error_code ? ERROR_LABEL[job.error_code] : undefined;
  // An abandoned publication keeps, as its detail, the reason it had stopped
  // for: a code of the server's, which has words here. Anything else is a
  // worker's own text.
  const abandonedFor =
    job.error_code === "publication_abandoned" && job.error_detail
      ? BLOCKED_LABEL[job.error_detail]
      : undefined;
  const title = subject.title || t("jobs.untitled");

  return (
    <li className="job-row">
      <div className="job-about">
        <strong>{title}</strong>
        {subject.artist ? (
          <small className="muted">{subject.artist}</small>
        ) : null}
        <small className="muted">
          {names.length
            ? t("jobs.askedBy", {
                names: new Intl.ListFormat(locale, {
                  style: "long",
                  type: "conjunction",
                }).format(names),
              })
            : t("jobs.nobodyLeft")}
          {" · "}
          {when.format(job.created_at)}
        </small>
        {job.requests
          .filter((request) => request.note)
          .map((request) => (
            <small key={request.id} className="job-note">
              {request.username ?? t("jobs.someone")}: {request.note}
            </small>
          ))}
        {group === "decide" && job.release_mbid ? (
          <small className="muted">{t("jobs.editionNamed")}</small>
        ) : null}
        {group === "running" && !stopped ? (
          <small className="muted">
            {[
              job.worker ? t("jobs.heldBy", { name: job.worker.name }) : null,
              phase ? t(phase) : job.phase,
              job.attempts > 1
                ? t("jobs.attempt", { count: job.attempts })
                : null,
            ]
              .filter(Boolean)
              .join(" · ")}
          </small>
        ) : null}
        {group === "running" && progress ? (
          <progress
            value={progress.value}
            max={progress.max}
            aria-label={t("jobs.progress", { title })}
          />
        ) : null}
        {stopped ? (
          <small className="error">
            {blockedLabel ? t(blockedLabel) : job.publication_blocked}
          </small>
        ) : null}
        {job.delivery ? (
          <small className="muted">
            {t("jobs.delivered", {
              delivered: job.delivery.delivered,
              count: job.delivery.total,
            })}
          </small>
        ) : null}
        {job.delivery?.missing.length ? (
          <details className="job-missing">
            <summary>
              {t("jobs.missing", { count: job.delivery.missing.length })}
            </summary>
            <ol>
              {job.delivery.missing.map((track) => (
                <li key={track.track_mbid}>{track.title}</li>
              ))}
            </ol>
          </details>
        ) : null}
        {group === "done" && job.error_code ? (
          <small className="muted">
            {errorLabel ? t(errorLabel) : job.error_code}
            {
              // Shown as text, whatever it holds.
              job.error_detail
                ? ` — ${abandonedFor ? t(abandonedFor) : job.error_detail}`
                : ""
            }
          </small>
        ) : null}
      </div>
      <span className={`badge ${stateTone(job)}`}>
        {stopped
          ? t("jobs.state.blocked")
          : stateLabel
            ? t(stateLabel)
            : job.state}
      </span>
      <div className="actions">
        {group === "decide" ? (
          <>
            <button
              type="button"
              disabled={busy}
              onClick={() => onDecide("approve")}
              aria-label={`${t("jobs.approve")}: ${title}`}
            >
              {t("jobs.approve")}
            </button>
            <Armed
              label="jobs.refuse"
              title={title}
              busy={busy}
              onConfirm={() => onDecide("refuse")}
            />
          </>
        ) : null}
        {stopped ? (
          <>
            <button
              type="button"
              disabled={busy}
              onClick={() => onDecide("retry")}
              aria-label={`${t("jobs.retry")}: ${title}`}
            >
              {t("jobs.retry")}
            </button>
            <Armed
              label="jobs.abandon"
              title={title}
              busy={busy}
              onConfirm={() => onDecide("abandon")}
            />
          </>
        ) : null}
        {
          // Until its files are the library's: a publication cannot be
          // cancelled, only retried or abandoned once it has stopped.
          group === "running" && job.state !== "publishing" ? (
            <Armed
              label="jobs.cancel"
              title={title}
              busy={busy}
              onConfirm={() => onDecide("cancel")}
            />
          ) : null
        }
      </div>
    </li>
  );
}

/**
 * A decision that ends a job: two clicks, the second within four seconds,
 * as a purge of missing files asks. The button keeps its place, so a second
 * click lands on the same control, and its name always says which decision
 * about which record: armed, it says first what it now shows.
 */
function Armed({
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
