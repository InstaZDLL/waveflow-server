// Maintenance › Requests › what this library lets each worker do (RFC-033
// decision 3). A worker declares, the library grants, and only what is both
// is in force.

import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useId, useState } from "react";

import {
  ApiError,
  grantLibraryWorker,
  type LibraryWorker,
  listLibraryWorkers,
  sessionGeneration,
} from "../../../api";
import {
  libraryWorkersQuery,
  requestCapabilitiesQuery,
} from "../../../api/queries";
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

/**
 * How many times one change is made on a grant that moves under it. A grant
 * moves when another manager writes it, which two people do not do three
 * times in the moment between a reading and a write.
 */
const GRANT_TRIES = 3;

export function GrantsPanel({ libraryId }: { libraryId: string }) {
  const { t } = useI18n();
  const client = useQueryClient();
  const { data: workers, error } = useQuery(libraryWorkersQuery(libraryId));
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const heading = useId();

  async function grant(workerId: string, capability: string, give: boolean) {
    setBusy(true);
    setFailed(false);
    try {
      const key = libraryWorkersQuery(libraryId).queryKey;
      // The server replaces the whole grant, so it is read again first and
      // sent back with this one change, and with what was read: what
      // another manager took away since this screen was drawn is not handed
      // back with it, and the server writes nothing if the grant moved
      // between this reading and the write. The one change is then made
      // again on the grant as it stands, a few times at most.
      // Asked outright and not through the cache, which would hand back a
      // reading already on its way, or wait for the network to come back.
      const generation = sessionGeneration;
      let granted: LibraryWorker | undefined;
      for (let tries = 1; !granted; tries += 1) {
        const workers = await listLibraryWorkers(libraryId);
        // Signed out, and somebody else in, while the grant was read: the
        // change was the account's that is gone, and is not written as
        // theirs.
        if (generation !== sessionGeneration) return;
        const held = workers.find(
          (candidate) => candidate.worker_id === workerId,
        )?.granted;
        if (!held) throw new Error("the worker is no longer listed");
        try {
          granted = await grantLibraryWorker(
            libraryId,
            workerId,
            give
              ? [...new Set([...held, capability])]
              : held.filter((other) => other !== capability),
            held,
          );
        } catch (cause) {
          const moved =
            cause instanceof ApiError && cause.code === "worker_grant_moved";
          if (!moved || tries >= GRANT_TRIES) throw cause;
        }
        if (generation !== sessionGeneration) return;
      }
      // The row says what the server answered; a reading asked before the
      // change is cancelled, since it would write the old grant back.
      await client.cancelQueries({ queryKey: key });
      if (generation !== sessionGeneration) return;
      client.setQueryData<LibraryWorker[]>(key, (current) =>
        current?.map((candidate) =>
          candidate.worker_id === granted.worker_id ? granted : candidate,
        ),
      );
      // Read again, for an answer that arrives out of its order.
      void client.invalidateQueries({ queryKey: key });
      // What the library offers its members follows from what its workers
      // are granted: the rail and the search page read it again.
      // A reading still on its way is given up first: it was asked before
      // the change, and where it is the first one an invalidation would
      // wait for its answer and keep it.
      const offers = requestCapabilitiesQuery().queryKey;
      await client.cancelQueries({ queryKey: offers });
      if (generation !== sessionGeneration) return;
      void client.invalidateQueries({ queryKey: offers });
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
                onGrant={(capability, give) =>
                  void grant(worker.worker_id, capability, give)
                }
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
  /** One capability, given or taken back. */
  onGrant: (capability: string, give: boolean) => void;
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
                  onChange={() => onGrant(capability, !granted)}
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
