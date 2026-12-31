import { Navigate } from "@tanstack/react-router";

import { useManageEntries } from "../../../app/manage-rail";
import { PageHeader } from "../../../components/layout/page-shell";
import { useI18n } from "../../../state/i18n";
import { useLibraryScope } from "../../../state/library-scope";
import { LibraryPanel } from "./library-panel";
import { ServerPanel } from "./server-panel";
import { UPKEEP_CARDS } from "./upkeep-cards";

/**
 * Manage's first page: what the active library waits for, when it was last
 * scanned, and what the server is doing.
 *
 * Built only from what the pages behind it already ask, each card under the
 * rule of the page it leads to: an account sees here what it may do there.
 * An account with nothing to manage has one page of the area left to it, the
 * quality of the files, and is sent to it; the redirect replaces its own
 * history entry, so Back does not land on an address that only sends the
 * visitor forward.
 */
export function OverviewPage() {
  const { t } = useI18n();
  const { active } = useLibraryScope();
  const entries = useManageEntries();
  if (entries.length === 0) {
    if (active) {
      return (
        <Navigate
          to="/maintenance/quality"
          search={{ verdict: undefined }}
          replace
        />
      );
    }
    return (
      <section>
        <PageHeader kicker={t("nav.manage")} title={t("manage.overview")} />
        <p className="muted">{t("maintenance.none")}</p>
      </section>
    );
  }
  const server = entries.some((entry) => entry.group === "server");
  return (
    <section className="overview-page">
      <PageHeader
        kicker={t("nav.manage")}
        title={t("manage.overview")}
        detail={t("overview.detail")}
      />
      {active ? (
        // Keyed by the library: a count, or a scan followed here, belongs to
        // the one it was about.
        <ul
          className="overview-cards"
          aria-label={t("nav.maintenance")}
          key={active.id}
        >
          {entries.map((entry) => {
            const Card = UPKEEP_CARDS[entry.to];
            return Card ? (
              <li key={entry.to}>
                <Card libraryId={active.id} entry={entry} />
              </li>
            ) : null;
          })}
        </ul>
      ) : null}
      <div className="overview-panels">
        {active ? <LibraryPanel key={active.id} library={active} /> : null}
        {server ? <ServerPanel /> : null}
      </div>
    </section>
  );
}
