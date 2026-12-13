// My requests (RFC-033): the records a member asked their libraries for, and
// what became of each. The follow-up of the "Request" under a search.

import { useInfiniteQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";

import { type MemberRequest, withdrawRequest } from "../../api";
import { myRequestsQuery } from "../../api/queries";
import { Armed } from "../../components/layout/armed-button";
import { Loading, PageHeader } from "../../components/layout/page-shell";
import { requestIsLive } from "../../lib/catalogue-records";
import {
  ERROR_LABEL,
  PHASE_LABEL,
  REQUEST_STATE_LABEL,
  requestTone,
} from "../../lib/job-labels";
import { type TranslationKey, useI18n } from "../../state/i18n";
import { useLibraryScope } from "../../state/library-scope";

export function MyRequestsPage() {
  const { t } = useI18n();
  const client = useQueryClient();
  const { libraries } = useLibraryScope();
  const listing = useInfiniteQuery(myRequestsQuery());
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<TranslationKey | null>(null);
  // Whether the page of older requests last asked for could not be read:
  // kept here, since the list read again on its own reads the pages it
  // holds and no further, and would take the failure back.
  const [olderFailed, setOlderFailed] = useState(false);

  async function withdraw(request: MemberRequest) {
    setBusy(true);
    setProblem(null);
    try {
      await withdrawRequest(request.id);
    } catch {
      setProblem("requests.withdrawFailed");
    } finally {
      setBusy(false);
      // Read again whatever was answered: a refusal means the list shown is
      // no longer the server's.
      void client.invalidateQueries({ queryKey: myRequestsQuery().queryKey });
    }
  }

  const requests = listing.data?.pages.flatMap((page) => page.requests) ?? [];
  return (
    <section className="my-requests">
      <PageHeader
        kicker={t("nav.group.library")}
        title={t("requests.title")}
        detail={t("requests.detail")}
      />
      {problem ? (
        <p className="error" role="alert">
          {t(problem)}
        </p>
      ) : null}
      {listing.data ? null : <Loading error={listing.error} />}
      {listing.data && requests.length === 0 ? (
        <p className="muted">
          {t("requests.none")} <Link to="/search">{t("requests.search")}</Link>
        </p>
      ) : null}
      {requests.length > 0 ? (
        <ul className="list resource-list">
          {requests.map((request) => (
            <RequestRow
              key={request.id}
              request={request}
              // Said only where it tells something: one library is no choice.
              library={
                libraries.length > 1
                  ? libraries.find(
                      (library) => library.id === request.library_id,
                    )?.name
                  : undefined
              }
              busy={busy}
              onWithdraw={() => void withdraw(request)}
            />
          ))}
        </ul>
      ) : null}
      {listing.hasNextPage && olderFailed ? (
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
    </section>
  );
}

function RequestRow({
  request,
  library,
  busy,
  onWithdraw,
}: {
  request: MemberRequest;
  library: string | undefined;
  busy: boolean;
  onWithdraw: () => void;
}) {
  const { t, locale } = useI18n();
  const { job } = request;
  const withdrawn = request.withdrawn_at !== null;
  const live = requestIsLive(request);
  const stateLabel = REQUEST_STATE_LABEL[job.state];
  const phase = job.phase ? PHASE_LABEL[job.phase] : undefined;
  const errorLabel = job.error_code ? ERROR_LABEL[job.error_code] : undefined;
  const when = new Intl.DateTimeFormat(locale, { dateStyle: "medium" }).format(
    request.created_at,
  );
  return (
    <li className="job-row">
      <div className="job-about">
        <strong>{request.title}</strong>
        <span className="muted">
          {[
            request.artist,
            when,
            library ? t("requests.inLibrary", { library }) : null,
          ]
            .filter(Boolean)
            .join(" · ")}
        </span>
        {request.note ? (
          <small className="job-note">
            {t("requests.yourNote", { note: request.note })}
          </small>
        ) : null}
        {live && job.phase ? (
          <small className="muted">{phase ? t(phase) : job.phase}</small>
        ) : null}
        {/* What a job went on to do for the others who asked is not a
            withdrawn request's to say. */}
        {!withdrawn && job.delivery ? (
          <small className="muted">
            {t("jobs.delivered", {
              delivered: job.delivery.delivered,
              count: job.delivery.total,
            })}
          </small>
        ) : null}
        {!withdrawn && job.delivery?.missing.length ? (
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
        {!withdrawn && !live && job.error_code ? (
          <small className="muted">
            {errorLabel ? t(errorLabel) : job.error_code}
          </small>
        ) : null}
      </div>
      {/* A request withdrawn says so, whatever its job went on to do for the
          others who asked. */}
      <span className={`badge ${withdrawn ? "" : requestTone(job.state)}`}>
        {withdrawn
          ? t("requests.state.withdrawn")
          : stateLabel
            ? t(stateLabel)
            : job.state}
      </span>
      {live ? (
        <div className="actions">
          <Armed
            label="requests.withdraw"
            title={request.title}
            busy={busy}
            onConfirm={onWithdraw}
          />
        </div>
      ) : null}
    </li>
  );
}
