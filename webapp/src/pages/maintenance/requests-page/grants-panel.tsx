// Maintenance › Requests › what this library lets each worker do (RFC-033
// decision 3). A worker declares, the library grants, and only what is both
// is in force.

import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useId, useState } from "react";

import { grantLibraryWorker, type LibraryWorker } from "../../../api";
import { libraryWorkersQuery } from "../../../api/queries";
import { type TranslationKey, useI18n } from "../../../state/i18n";

/**
 * What a capability lets a worker do, in words. One this client has no words
 * for is shown as the server spells it: a newer server's capability can still
 * be granted or taken back from here.
 */
const CAPABILITY_LABEL: Record<string, TranslationKey> = {
  "job:acquire.release": "jobs.capability.acquireRelease",
  "job:acquire.recording": "jobs.capability.acquireRecording",
  "job:acquire.clip": "jobs.capability.acquireClip",
  "catalog:read": "jobs.capability.catalogRead",
  "audio:read": "jobs.capability.audioRead",
  "library:deliver": "jobs.capability.deliver",
  "request:create": "jobs.capability.requestCreate",
};

export function GrantsPanel({ libraryId }: { libraryId: string }) {
  const { t } = useI18n();
  const client = useQueryClient();
  const { data: workers, error } = useQuery(libraryWorkersQuery(libraryId));
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const heading = useId();

  async function grant(worker: LibraryWorker, capabilities: string[]) {
    setBusy(true);
    setFailed(false);
    try {
      const granted = await grantLibraryWorker(
        libraryId,
        worker.worker_id,
        capabilities,
      );
      const key = libraryWorkersQuery(libraryId).queryKey;
      // The row says what the server answered; a reading asked before the
      // change is cancelled, since it would write the old grant back.
      await client.cancelQueries({ queryKey: key });
      client.setQueryData<LibraryWorker[]>(key, (current) =>
        current?.map((candidate) =>
          candidate.worker_id === granted.worker_id ? granted : candidate,
        ),
      );
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }

  return (
    <article className="admin-panel job-grants" aria-labelledby={heading}>
      <h3 id={heading}>{t("jobs.grants.title")}</h3>
      <p className="muted">{t("jobs.grants.detail")}</p>
      {failed ? (
        <p className="error" role="alert">
          {t("jobs.grants.error")}
        </p>
      ) : null}
      {workers ? (
        workers.length ? (
          <ul className="list job-workers">
            {workers.map((worker) => (
              <WorkerGrants
                key={worker.worker_id}
                worker={worker}
                busy={busy}
                onGrant={(capabilities) => void grant(worker, capabilities)}
              />
            ))}
          </ul>
        ) : (
          <p className="muted">{t("jobs.grants.none")}</p>
        )
      ) : error ? (
        // A list that could not be read is not an empty one.
        <p className="error" role="alert">
          {t("common.loadError")}
        </p>
      ) : null}
    </article>
  );
}

function WorkerGrants({
  worker,
  busy,
  onGrant,
}: {
  worker: LibraryWorker;
  busy: boolean;
  onGrant: (capabilities: string[]) => void;
}) {
  const { t, locale } = useI18n();
  // What it declared, and what it is still granted though it no longer
  // declares it: a grant left behind can be taken back from here.
  const offered = [...new Set([...worker.declared, ...worker.granted])].sort();
  const seen =
    worker.last_seen_at === null
      ? t("workers.neverSeen")
      : t("workers.lastSeen", {
          when: new Intl.DateTimeFormat(locale, {
            dateStyle: "medium",
            timeStyle: "short",
          }).format(worker.last_seen_at),
        });
  return (
    <li>
      <div className="job-worker">
        <strong>{worker.name}</strong>
        {worker.disabled ? (
          <small className="muted"> — {t("jobs.grants.disabled")}</small>
        ) : null}
        {worker.description ? (
          <small className="muted">{worker.description}</small>
        ) : null}
        <small className="muted">{seen}</small>
      </div>
      {offered.length ? (
        <fieldset className="job-capabilities" disabled={busy}>
          <legend className="visually-hidden">
            {t("jobs.grants.of", { name: worker.name })}
          </legend>
          {offered.map((capability) => {
            const granted = worker.granted.includes(capability);
            const label = CAPABILITY_LABEL[capability];
            return (
              <label key={capability}>
                <input
                  type="checkbox"
                  checked={granted}
                  onChange={() =>
                    onGrant(
                      granted
                        ? worker.granted.filter((held) => held !== capability)
                        : [...worker.granted, capability],
                    )
                  }
                />
                <span>{label ? t(label) : capability}</span>
                {
                  // Granted, and not in force: the worker no longer declares
                  // it under its current token, or an administrator turned
                  // the worker off.
                  granted && !worker.in_force.includes(capability) ? (
                    <small className="muted">
                      {t("jobs.grants.notInForce")}
                    </small>
                  ) : null
                }
              </label>
            );
          })}
        </fieldset>
      ) : (
        <small className="muted">{t("jobs.grants.declaresNothing")}</small>
      )}
    </li>
  );
}
