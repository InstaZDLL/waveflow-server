import { PageHeader } from "../../../components/layout/page-shell";
import { useI18n } from "../../../state/i18n";
import {
  mayCorrectTracks,
  useLibraryScope,
} from "../../../state/library-scope";
import { GrantsPanel } from "./grants-panel";
import { JobsReview } from "./jobs-review";
import { PolicyPanel } from "./policy-panel";

/**
 * "Requests" (RFC-033): what members ask this library for, and the workers
 * that fetch it, for the library's owners and managers.
 *
 * Three things are decided here, and nowhere else. Whether records can be
 * asked for at all, and whether each request waits for an approval. What each
 * worker registered on the server may do in this library, which starts as
 * nothing. And each job: approved with the edition it will fetch, refused,
 * cancelled, and for a publication that stopped, tried again or given up.
 *
 * The jobs come first, since they are what somebody is waiting on; the two
 * settings follow, and are changed once.
 */
export function RequestsPage() {
  const { t } = useI18n();
  const { active, ready } = useLibraryScope();
  const may = mayCorrectTracks(active ?? undefined);

  const header = (
    <PageHeader
      kicker={t("nav.maintenance")}
      title={t("nav.requests")}
      detail={t("jobs.detail")}
    />
  );

  if (!active || !may) {
    return (
      <section>
        {header}
        {ready ? (
          <p className="muted">
            {t(active ? "jobs.notYours" : "folders.noLibrary")}
          </p>
        ) : null}
      </section>
    );
  }

  return (
    // Keyed by the library: a decision half taken, a dialog open or an error
    // shown belong to the library they were about.
    <section className="requests-page" key={active.id}>
      {header}
      <JobsReview libraryId={active.id} />
      <div className="admin-grid">
        <PolicyPanel libraryId={active.id} />
        <GrantsPanel libraryId={active.id} />
      </div>
    </section>
  );
}
