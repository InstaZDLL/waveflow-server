// Maintenance › Requests › approving a job: the edition it will fetch.
//
// A member asks for a record, and a record has editions: a standard one, a
// deluxe one, a reissue, each with its own tracklist. The approval names one
// (RFC-033 decision 4), and the worker fetches that one and no other. The
// editions come from MusicBrainz through the server, found by the title and
// artist the request gave and kept to the record's release group.

import { useQuery } from "@tanstack/react-query";
import { useEffect, useId, useRef, useState } from "react";

import {
  ApiError,
  approveLibraryJob,
  type CatalogueRelease,
  type Job,
  pastedRelease,
} from "../../../api";
import {
  catalogueEditionsQuery,
  catalogueReleaseQuery,
} from "../../../api/queries";
import { Icon } from "../../../components/layout/icons";
import { Waiting } from "../../../components/layout/page-shell";
import { type TranslationKey, useI18n } from "../../../state/i18n";
import { jobSubject, trackLength } from "./job-text";

/** What the server said when it would not approve, in this screen's words. */
function refusal(cause: unknown): TranslationKey {
  if (!(cause instanceof ApiError)) return "jobs.actionFailed";
  if (cause.code === "edition_not_in_group") return "jobs.edition.otherRecord";
  if (cause.code === "musicbrainz_unavailable") return "jobs.catalogueDown";
  // Not this account's to decide any more, or gone.
  if (cause.status === 404) return "jobs.changed";
  // No longer pending, or still pending with its edition already named by
  // another request of the library: the answer does not say which.
  if (cause.status === 409) return "jobs.edition.conflict";
  if (cause.status === 422) return "jobs.edition.refused";
  return "jobs.actionFailed";
}

export function EditionDialog({
  libraryId,
  job,
  onClose,
  onSettled,
  onProblem,
  onMoved,
}: {
  libraryId: string;
  job: Job;
  onClose: () => void;
  /** An approval was answered, either way: the list is to be read again. */
  onSettled: () => void;
  /** An approval was refused, and the dialog is not there to say so. */
  onProblem: (problem: TranslationKey) => void;
  /**
   * Whether the dialog is saying its approval met a conflict, which the list
   * read again may take it away for.
   */
  onMoved: (told: boolean) => void;
}) {
  const { t } = useI18n();
  const dialog = useRef<HTMLDialogElement>(null);
  // An approval may wait on MusicBrainz for minutes, and the dialog can be
  // closed meanwhile, or taken off the page because the job was decided from
  // another screen: its answer is then the page's to show.
  const closed = useRef(false);
  const titleId = useId();
  const pasteId = useId();
  const group = job.release_group_mbid ?? "";
  // Read once, as the dialog opens: the search is about what was asked for,
  // whatever the job comes to say while the list is read again under it.
  const [subject] = useState(() => jobSubject(job));
  // One edition at a time, from one of two places. What is pasted governs
  // while there is anything in the field, so text that no longer reads as a
  // release leaves nothing chosen instead of what was pasted before.
  const [picked, setPicked] = useState<string | null>(null);
  const [pasted, setPasted] = useState("");
  const chosen = pasted.trim() ? pastedRelease(pasted) : picked;
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<TranslationKey | null>(null);

  // A record that names no group, or a request left with no title, cannot
  // be searched for: the list is empty and an edition is pasted.
  const searchable = group !== "" && subject.title !== "";
  const editions = useQuery({
    ...catalogueEditionsQuery(group, subject.title, subject.artist),
    enabled: searchable,
  });
  const detail = useQuery(catalogueReleaseQuery(chosen));
  // An edition of another record is refused by the server; said here first,
  // since a pasted identifier is where it happens.
  const elsewhere =
    detail.data !== undefined &&
    detail.data.release_group.release_group_mbid !== group;
  // MusicBrainz knows no such release, or lists it in a way no edition is
  // frozen from: an approval would be answered the same.
  const unfit =
    detail.error instanceof ApiError &&
    (detail.error.status === 404 || detail.error.status === 422);
  // Asked for and not answered yet. An edition MusicBrainz could not be
  // asked about is neither: an approval waits on it far longer than a
  // lookup does, so it can still be sent, with the failure said above it.
  const unread = chosen !== null && !detail.data && !detail.error;

  useEffect(() => {
    const node = dialog.current;
    if (node && !node.open) node.showModal();
    // Taking a dialog off the page fires no `close`. Set back on the way in,
    // for the mount React repeats in development.
    closed.current = false;
    return () => {
      closed.current = true;
    };
  }, []);

  /**
   * What the dialog says of the last approval, or nothing. A conflict may
   * mean the job is no longer to decide, and the list read again then takes
   * this dialog away with what it says: the page is told while it is said,
   * to say it then, and no longer once it is not.
   */
  function say(said: TranslationKey | null) {
    setProblem(said);
    onMoved(said === "jobs.edition.conflict");
  }

  async function approve() {
    if (!chosen) return;
    setBusy(true);
    say(null);
    try {
      await approveLibraryJob(libraryId, job.id, chosen);
      dialog.current?.close();
    } catch (cause) {
      const said = refusal(cause);
      // A job that is gone is nothing to choose an edition for. Told to the
      // page before the dialog is closed, whose `close` event comes later.
      const gone = said === "jobs.changed";
      if (gone || closed.current) onProblem(said);
      else say(said);
      if (gone) dialog.current?.close();
    } finally {
      setBusy(false);
      // Whatever was answered, the list shown may no longer be the server's.
      onSettled();
    }
  }

  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: Escape closes a <dialog> natively
    <dialog
      ref={dialog}
      className="folder-picker edition-dialog"
      aria-labelledby={titleId}
      aria-busy={busy}
      onClose={() => {
        closed.current = true;
        onClose();
      }}
      onClick={(event) => {
        // A click on the backdrop lands on the dialog itself, outside its box.
        const node = dialog.current;
        if (!node || event.target !== node) return;
        const box = node.getBoundingClientRect();
        const inside =
          event.clientX >= box.left &&
          event.clientX <= box.right &&
          event.clientY >= box.top &&
          event.clientY <= box.bottom;
        if (!inside) node.close();
      }}
    >
      <header>
        <h2 id={titleId}>
          {t("jobs.edition.title", {
            title: subject.title || t("jobs.untitled"),
          })}
        </h2>
        <button
          type="button"
          className="properties-close"
          aria-label={t("jobs.edition.close")}
          onClick={() => dialog.current?.close()}
        >
          <Icon name="close" />
        </button>
      </header>
      <p className="muted">{t("jobs.edition.detail")}</p>

      {!searchable || editions.data?.length === 0 ? (
        <p className="muted" role="status">
          {t("jobs.edition.none")}
        </p>
      ) : editions.data ? (
        <ul className="folder-pick-list edition-list">
          {editions.data.map((edition) => (
            <li key={edition.release_mbid}>
              <label>
                <input
                  type="radio"
                  name={`${titleId}-edition`}
                  checked={chosen === edition.release_mbid}
                  // What is shown is what was sent, until it is answered.
                  disabled={busy}
                  onChange={() => {
                    // Picked from the list: what was pasted no longer says
                    // anything, and is cleared with it.
                    setPicked(edition.release_mbid);
                    setPasted("");
                    say(null);
                  }}
                />
                <span>
                  <strong>{edition.title}</strong>
                  <small className="muted">{editionLine(edition, t)}</small>
                </span>
              </label>
            </li>
          ))}
        </ul>
      ) : editions.error ? (
        <div className="edition-failed">
          <p className="error" role="alert">
            {t(
              editions.error instanceof ApiError &&
                editions.error.code === "musicbrainz_unavailable"
                ? "jobs.catalogueDown"
                : "common.loadError",
            )}
          </p>
          <button
            type="button"
            disabled={editions.isFetching}
            onClick={() => void editions.refetch()}
          >
            {t("jobs.retry")}
          </button>
        </div>
      ) : (
        <Waiting />
      )}

      <div className="edition-paste">
        <label htmlFor={pasteId}>{t("jobs.edition.paste")}</label>
        <input
          id={pasteId}
          value={pasted}
          maxLength={200}
          spellCheck={false}
          autoComplete="off"
          readOnly={busy}
          onChange={(event) => {
            setPasted(event.target.value);
            say(null);
          }}
        />
        {pasted.trim() && chosen === null ? (
          <small className="muted" role="status">
            {t("jobs.edition.pasteUnread")}
          </small>
        ) : null}
      </div>

      {chosen ? (
        detail.data ? (
          <section className="edition-tracks" aria-live="polite">
            <h3>
              {t("common.tracks", { count: detail.data.tracks.length })}
              {" — "}
              {detail.data.title}
            </h3>
            {elsewhere ? (
              <p className="error" role="alert">
                {t("jobs.edition.otherRecord")}
              </p>
            ) : null}
            <ol>
              {detail.data.tracks.map((track) => (
                <li key={track.track_mbid}>
                  <span>{track.title}</span>
                  <small className="muted">
                    {trackLength(track.length_ms)}
                  </small>
                </li>
              ))}
            </ol>
          </section>
        ) : detail.error ? (
          <div className="edition-failed">
            <p className="error" role="alert">
              {t(
                detail.error instanceof ApiError
                  ? detail.error.code === "musicbrainz_unavailable"
                    ? "jobs.catalogueDown"
                    : detail.error.status === 404
                      ? "jobs.edition.unknown"
                      : detail.error.status === 422
                        ? "jobs.edition.refused"
                        : "common.loadError"
                  : "common.loadError",
              )}
            </p>
            {unfit ? null : (
              // Asking again can only help where MusicBrainz was not reached.
              <button type="button" onClick={() => void detail.refetch()}>
                {t("jobs.retry")}
              </button>
            )}
          </div>
        ) : (
          <Waiting />
        )
      ) : null}

      {problem ? (
        <p className="error" role="alert">
          {t(problem)}
        </p>
      ) : null}
      <div className="actions">
        <button
          type="button"
          // Not before the edition has been shown or said to be unreadable,
          // and not one an approval would refuse.
          disabled={busy || !chosen || unread || unfit || elsewhere}
          onClick={() => void approve()}
        >
          {t("jobs.edition.approve")}
        </button>
        <button type="button" onClick={() => dialog.current?.close()}>
          {t("common.cancel")}
        </button>
      </div>
    </dialog>
  );
}

/**
 * What tells one edition from another, on one line: when and where it came
 * out, how many tracks, and its status when it is not an official one.
 */
function editionLine(
  edition: CatalogueRelease,
  t: ReturnType<typeof useI18n>["t"],
): string {
  return [
    edition.artist,
    edition.date,
    edition.country,
    edition.track_count === null
      ? null
      : t("common.tracks", { count: edition.track_count }),
    edition.status && edition.status !== "Official" ? edition.status : null,
    ...edition.release_group.secondary_types,
  ]
    .filter(Boolean)
    .join(" · ");
}
