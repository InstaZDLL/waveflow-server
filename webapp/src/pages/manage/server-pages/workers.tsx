// Manage › Workers: the registry of external workers
// (RFC-033). Registering one hands it a token of its own and grants it nothing
// else; what it may do in a library is granted later, by the people concerned.

import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";

import {
  ApiError,
  deleteWorker,
  registerWorker,
  rotateWorkerToken,
  updateWorker,
  type Worker,
  type WorkerRegistry,
} from "../../../api";
import { workersQuery } from "../../../api/queries";
import { PageHeader, useReload } from "../../../components/layout/page-shell";
import { useI18n } from "../../../state/i18n";

/**
 * A token just issued, and the worker it belongs to — by id, since a name can
 * pass from one worker to another while the token is still on screen — with
 * when it was issued, so a later rotation, made here or in another panel, is
 * seen to have replaced it.
 */
type Issued = { id: string; name: string; secret: string; issuedAt: number };

export function WorkersPage() {
  const { t } = useI18n();
  return (
    <section className="admin-page">
      <PageHeader
        kicker={t("nav.group.server")}
        title={t("workers.panel")}
        detail={t("workers.detail")}
      />
      <WorkersPanel />
    </section>
  );
}

function WorkersPanel() {
  const { t } = useI18n();
  const reload = useReload(workersQuery().queryKey);
  const queryClient = useQueryClient();
  const { data: registry, error } = useQuery(workersQuery());
  const [name, setName] = useState("");
  const [description, setDescription] = useState("");
  const [issued, setIssued] = useState<Issued | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  /**
   * Puts a worker the server just answered with into the cached registry, in
   * place or at the end. A reading already on its way is cancelled first: it
   * was asked before this change and would write the old state over it.
   */
  async function show(worker: Worker) {
    await queryClient.cancelQueries({ queryKey: workersQuery().queryKey });
    queryClient.setQueryData<WorkerRegistry>(
      workersQuery().queryKey,
      (registry) =>
        registry && {
          ...registry,
          workers: registry.workers.some(
            (candidate) => candidate.id === worker.id,
          )
            ? registry.workers.map((candidate) =>
                candidate.id === worker.id ? worker : candidate,
              )
            : [...registry.workers, worker],
        },
    );
  }

  /** Runs one change, says what went wrong, and reads the registry again. */
  async function act(change: () => Promise<void>) {
    setBusy(true);
    setFailure(null);
    try {
      await change();
      reload();
    } catch (cause) {
      setFailure(
        cause instanceof ApiError && cause.status === 409
          ? t("workers.nameTaken")
          : t("workers.error"),
      );
    } finally {
      setBusy(false);
    }
  }

  function register(event: FormEvent) {
    event.preventDefault();
    void act(async () => {
      const { secret, ...created } = await registerWorker(
        name.trim(),
        description.trim(),
      );
      setName("");
      setDescription("");
      // In the list at once, so that a worker missing from it has been
      // deleted, not merely not read yet.
      await show(created);
      // Shown once and never again: only its SHA-256 hash is stored.
      setIssued({
        id: created.id,
        name: created.name,
        secret,
        issuedAt: created.token_issued_at,
      });
    });
  }

  function rotate(worker: Worker) {
    void act(async () => {
      const { secret, ...rotated } = await rotateWorkerToken(worker.id);
      // The row takes the new token's state at once: a list that fails to
      // reload must not keep showing the old token's hello as current.
      await show(rotated);
      setIssued({
        id: rotated.id,
        name: rotated.name,
        secret,
        issuedAt: rotated.token_issued_at,
      });
    });
  }

  /**
   * Whether the registry shows that this token no longer works — its worker
   * deleted, or given a newer token — here or in another panel. Offering it
   * to copy would install a dead credential. The worker a token was issued
   * for is put in the list when it is issued, so its absence from a list that
   * was read is a deletion, never a reading that has not caught up.
   */
  function stale(token: Issued) {
    if (registry === undefined) return false;
    const current = registry.workers.find((worker) => worker.id === token.id);
    return current === undefined || current.token_issued_at > token.issuedAt;
  }

  return (
    <article className="admin-panel workers-panel">
      {registry && !registry.enabled ? (
        <p className="notice">{t("workers.off")}</p>
      ) : null}
      <form className="inline-form" onSubmit={register}>
        <input
          value={name}
          onChange={(event) => setName(event.target.value)}
          placeholder={t("workers.name")}
          aria-label={t("workers.name")}
          maxLength={64}
          required
        />
        <input
          value={description}
          onChange={(event) => setDescription(event.target.value)}
          placeholder={t("workers.description")}
          aria-label={t("workers.description")}
          maxLength={500}
        />
        <button type="submit" disabled={busy}>
          {t("workers.register")}
        </button>
      </form>
      {failure ? (
        <p className="error" role="alert">
          {failure}
        </p>
      ) : null}
      {issued && !stale(issued) ? (
        <p className="notice">
          {t("workers.tokenOnce", {
            // Named as the registry now names it, which a rename since does
            // not leave behind.
            name:
              registry?.workers.find((worker) => worker.id === issued.id)
                ?.name ?? issued.name,
          })}{" "}
          <code className="secret-output">{issued.secret}</code>
        </p>
      ) : null}
      {registry ? (
        registry.workers.length ? (
          <ul className="list resource-list">
            {registry.workers.map((worker) => (
              <WorkerRow
                key={worker.id}
                worker={worker}
                busy={busy}
                onToggle={() =>
                  void act(async () => {
                    // The row says what the server answered, even if the
                    // reading that follows fails.
                    await show(
                      await updateWorker(worker.id, {
                        disabled: !worker.disabled,
                      }),
                    );
                  })
                }
                onRotate={() => rotate(worker)}
                onDelete={() =>
                  void act(async () => {
                    await deleteWorker(worker.id);
                    // Gone from what is shown at once, so a reading that then
                    // fails cannot bring it back, and a second click cannot
                    // ask for a worker that no longer exists. A reading asked
                    // before the deletion is cancelled for the same reason.
                    await queryClient.cancelQueries({
                      queryKey: workersQuery().queryKey,
                    });
                    queryClient.setQueryData<WorkerRegistry>(
                      workersQuery().queryKey,
                      (registry) =>
                        registry && {
                          ...registry,
                          workers: registry.workers.filter(
                            (candidate) => candidate.id !== worker.id,
                          ),
                        },
                    );
                    if (issued?.id === worker.id) setIssued(null);
                  })
                }
              />
            ))}
          </ul>
        ) : (
          <p className="muted">{t("workers.none")}</p>
        )
      ) : error ? (
        // A registry that could not be read is not an empty one.
        <p className="error" role="alert">
          {t("common.loadError")}
        </p>
      ) : null}
    </article>
  );
}

function WorkerRow({
  worker,
  busy,
  onToggle,
  onRotate,
  onDelete,
}: {
  worker: Worker;
  busy: boolean;
  onToggle: () => void;
  onRotate: () => void;
  onDelete: () => void;
}) {
  const { t, locale } = useI18n();
  // Deleting asks twice, as deleting an account does: the token stops at once
  // and the registration cannot be brought back.
  const [arming, setArming] = useState(false);
  const seen =
    worker.last_seen_at === null
      ? t("workers.neverSeen")
      : t("workers.lastSeen", {
          when: new Intl.DateTimeFormat(locale, {
            dateStyle: "medium",
            timeStyle: "short",
          }).format(worker.last_seen_at),
        });
  const software =
    worker.software_name && worker.software_version
      ? `${worker.software_name} ${worker.software_version}`
      : null;
  return (
    <li>
      <div>
        <strong>{worker.name}</strong>
        {worker.disabled ? (
          <small className="muted"> — {t("workers.disabled")}</small>
        ) : null}
        {worker.description ? (
          <small className="muted">{worker.description}</small>
        ) : null}
        <small className="muted">
          {software ? `${software} · ` : ""}
          {seen}
          {
            // A rotation keeps what the old token last said; until the new
            // one says hello, that is history, not a reconnection.
            worker.last_seen_at !== null && !worker.greeted_with_current_token
              ? ` · ${t("workers.notSinceToken")}`
              : ""
          }
          {worker.last_seen_at !== null && worker.protocol === null
            ? ` · ${t("workers.noProtocol")}`
            : ""}
        </small>
        {worker.capabilities.length ? (
          <small className="muted">
            {t("workers.capabilities", {
              list: worker.capabilities.join(", "),
            })}
          </small>
        ) : null}
      </div>
      <div className="actions">
        <button
          type="button"
          disabled={busy}
          onClick={onToggle}
          aria-label={`${worker.disabled ? t("admin.enable") : t("admin.disable")}: ${worker.name}`}
        >
          {worker.disabled ? t("admin.enable") : t("admin.disable")}
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={onRotate}
          aria-label={`${t("workers.rotate")}: ${worker.name}`}
        >
          {t("workers.rotate")}
        </button>
        {arming ? (
          <>
            <button
              type="button"
              className="danger"
              disabled={busy}
              onClick={() => {
                setArming(false);
                onDelete();
              }}
            >
              {t("workers.deleteConfirm", { name: worker.name })}
            </button>
            <button type="button" onClick={() => setArming(false)}>
              {t("common.cancel")}
            </button>
          </>
        ) : (
          <button
            type="button"
            className="danger"
            disabled={busy}
            onClick={() => setArming(true)}
            aria-label={`${t("workers.delete")}: ${worker.name}`}
          >
            {t("workers.delete")}
          </button>
        )}
      </div>
    </li>
  );
}
