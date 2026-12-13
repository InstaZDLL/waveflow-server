// Maintenance › Requests › the jobs of one library, in three lists: what
// waits for a decision, what is being fetched, and what is over.

import {
  useInfiniteQuery,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { useEffect, useMemo, useRef, useState } from "react";

import {
  ApiError,
  abandonJobPublication,
  approveLibraryJob,
  cancelLibraryJob,
  type Job,
  refuseLibraryJob,
  retryJobPublication,
} from "../../../api";
import {
  libraryJobsInStateQuery,
  libraryJobsQuery,
} from "../../../api/queries";
import { Loading } from "../../../components/layout/page-shell";
import { type TranslationKey, useI18n } from "../../../state/i18n";
import { EditionDialog } from "./edition-dialog";
import { type Decision, JobRow } from "./job-row";
import { type JobGroup, jobGroup, mergedJobs } from "./job-text";

const GROUPS: { group: JobGroup; titleKey: TranslationKey }[] = [
  { group: "decide", titleKey: "jobs.toDecide" },
  { group: "running", titleKey: "jobs.running" },
  { group: "done", titleKey: "jobs.done" },
];

/** What the server said when a decision was not taken. */
function refusal(decision: Decision, cause: unknown): TranslationKey {
  if (!(cause instanceof ApiError)) return "jobs.actionFailed";
  if (cause.code === "musicbrainz_unavailable") return "jobs.catalogueDown";
  // Approved from its row, a job is approved with the edition its request
  // named and no other: one MusicBrainz does not know, or files under
  // another record, leaves nothing to do but refuse.
  if (decision === "approve" && cause.status === 422) {
    return "jobs.namedEditionRefused";
  }
  if (decision === "abandon") {
    // The request gave up waiting; the files are still being taken back.
    if (cause.status === 408) return "jobs.abandonRunning";
    // A file could not be read or removed this time. What was already
    // removed stays removed, and abandoning again goes on from there.
    if (cause.status === 503) return "jobs.abandonAgain";
  }
  // The job moved on meanwhile: decided from another screen, claimed by a
  // worker, withdrawn, or already being abandoned.
  if (cause.status === 409 || cause.status === 404) return "jobs.changed";
  return "jobs.actionFailed";
}

export function JobsReview({ libraryId }: { libraryId: string }) {
  const { t } = useI18n();
  const client = useQueryClient();
  const listing = useInfiniteQuery(libraryJobsQuery(libraryId));
  // What waits on somebody, asked apart: a request to decide or a
  // publication that stopped is not left behind a hundred newer jobs.
  const pending = useQuery(libraryJobsInStateQuery(libraryId, "pending"));
  const publishing = useQuery(libraryJobsInStateQuery(libraryId, "publishing"));
  const jobs = useMemo(
    () =>
      mergedJobs(
        listing.data?.pages.flatMap((page) => page.jobs) ?? [],
        pending.data?.jobs ?? [],
        publishing.data?.jobs ?? [],
      ),
    [listing.data, pending.data, publishing.data],
  );
  // More than a page of jobs are in one of the two states, so the oldest
  // of them are in that reading no longer, and in the list only as far as
  // it has been read: some may be missing, which the page says without
  // counting them. Once the list's last page is read, none is.
  const cut =
    listing.hasNextPage &&
    Boolean(pending.data?.next_cursor || publishing.data?.next_cursor);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<TranslationKey | null>(null);
  // Whether the page of older requests last asked for could not be read.
  // Kept here and not read off the query: the list is read again every few
  // seconds, the pages it holds and no further, and that reading succeeding
  // would take the failure away while the page is still unread.
  const [olderFailed, setOlderFailed] = useState(false);
  // The job whose edition is being chosen, by id: the list is read again
  // under the dialog, and the job it shows is the list's.
  const [choosing, setChoosing] = useState<string | null>(null);
  const chosenJob = jobs.find(
    (job) => job.id === choosing && jobGroup(job) === "decide",
  );
  // Whether the dialog is saying its approval met a conflict. A 409 does
  // not say whether this job moved on or another already names the edition,
  // so the dialog keeps the refusal and the list read again decides.
  const moved = useRef(false);
  // Decided from another screen, or gone from the list: the dialog closes,
  // and does not come back on its own if the job is listed again. A refusal
  // it was showing went with it, and is said here.
  useEffect(() => {
    if (choosing === null || chosenJob) return;
    setChoosing(null);
    if (moved.current) setProblem("jobs.changed");
    moved.current = false;
  }, [choosing, chosenJob]);

  function reload() {
    // The prefix of the three readings' keys.
    void client.invalidateQueries({ queryKey: ["library-jobs", libraryId] });
  }

  async function decide(job: Job, decision: Decision) {
    // A job that named no edition is approved with one, chosen in a dialog.
    if (decision === "approve" && !job.release_mbid) {
      setProblem(null);
      moved.current = false;
      setChoosing(job.id);
      return;
    }
    setBusy(true);
    setProblem(null);
    try {
      if (decision === "approve") await approveLibraryJob(libraryId, job.id);
      else if (decision === "refuse") await refuseLibraryJob(libraryId, job.id);
      else if (decision === "cancel") await cancelLibraryJob(libraryId, job.id);
      else if (decision === "retry") {
        await retryJobPublication(libraryId, job.id);
      } else await abandonJobPublication(libraryId, job.id);
    } catch (cause) {
      setProblem(refusal(decision, cause));
    } finally {
      setBusy(false);
      // Read again whatever was answered: a refusal means the list shown is
      // no longer the server's.
      reload();
    }
  }

  if (!listing.data) return <Loading error={listing.error} />;

  return (
    <div className="jobs-review">
      {problem ? (
        <p className="error" role="alert">
          {t(problem)}
        </p>
      ) : null}
      {pending.error || publishing.error ? (
        // The two readings that keep an old request or a stopped publication
        // from going unseen: without one of them the lists may be short, and
        // an empty list would not say so.
        <div className="jobs-incomplete">
          <p className="error" role="alert">
            {t("jobs.incomplete")}
          </p>
          <button type="button" onClick={reload}>
            {t("jobs.retry")}
          </button>
        </div>
      ) : null}
      {cut ? <p className="muted jobs-cut">{t("jobs.cut")}</p> : null}
      {jobs.length === 0 ? <p className="muted">{t("jobs.none")}</p> : null}
      {GROUPS.map(({ group, titleKey }) => {
        const listed = jobs.filter((job) => jobGroup(job) === group);
        if (listed.length === 0) return null;
        return (
          <section key={group} className={`jobs-${group}`}>
            <h3>
              {t(titleKey)}{" "}
              <small className="muted jobs-count">{listed.length}</small>
            </h3>
            <ul className="list resource-list">
              {listed.map((job) => (
                <JobRow
                  key={job.id}
                  job={job}
                  busy={busy}
                  onDecide={(decision) => void decide(job, decision)}
                />
              ))}
            </ul>
          </section>
        );
      })}
      {listing.hasNextPage && olderFailed ? (
        // The lists stay as they were, and the button asks again.
        <p className="error" role="alert">
          {t("jobs.olderFailed")}
        </p>
      ) : null}
      {listing.hasNextPage ? (
        <button
          type="button"
          disabled={listing.isFetchingNextPage}
          onClick={() =>
            void listing
              .fetchNextPage()
              .then((read) => setOlderFailed(read.isFetchNextPageError))
          }
        >
          {t("jobs.older")}
        </button>
      ) : null}
      {chosenJob ? (
        <EditionDialog
          libraryId={libraryId}
          job={chosenJob}
          onClose={() => {
            // Closed by hand: what it said has been read.
            moved.current = false;
            setChoosing(null);
          }}
          onSettled={reload}
          onProblem={setProblem}
          onMoved={(told) => {
            moved.current = told;
          }}
        />
      ) : null}
    </div>
  );
}
