// The overview's cards: one per upkeep page, with how much waits there.

import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";
import {
  attentionSummaryQuery,
  duplicatesQuery,
  enrichmentStatusQuery,
  libraryJobsInStateQuery,
  qualitySummaryQuery,
  unavailableTracksQuery,
} from "../../../api/queries";
import type { ManageEntry } from "../../../app/manage-entries";
import { Icon } from "../../../components/layout/icons";
import { analysisIsWorking } from "../../../lib/quality";
import { useI18n } from "../../../state/i18n";
import { blocked } from "../requests-page/job-text";

/** How often the quality is counted again while the analysis works. */
const ANALYSIS_REFRESH_MS = 10_000;

type CardProps = { libraryId: string; entry: ManageEntry };

/**
 * One card: the page's sign and name, how much waits there, and what is
 * counted where the name alone does not say it.
 */
function UpkeepCard({
  entry,
  count,
  more = false,
  failed,
  note,
}: {
  entry: ManageEntry;
  /** `undefined` while it is not known; `null` where there is none to give. */
  count: number | null | undefined;
  /** The count is a floor: there are more than were read. */
  more?: boolean;
  failed: boolean;
  note?: string;
}) {
  const { t, locale } = useI18n();
  let value: ReactNode;
  if (count === undefined || count === null) {
    // Nothing to say in figures, which is not a zero.
    value = <span className="overview-count none">–</span>;
  } else {
    value = (
      <span className={`overview-count${count === 0 ? " none" : ""}`}>
        {new Intl.NumberFormat(locale).format(count)}
        {more ? "+" : ""}
      </span>
    );
  }
  const waiting = count === undefined && !failed;
  return (
    <Link to={entry.to} className="overview-card" aria-busy={waiting}>
      <span className="overview-icon">
        <Icon name={entry.icon} />
      </span>
      {value}
      <strong>{t(entry.labelKey)}</strong>
      {failed ? (
        <small className="error">{t("common.loadError")}</small>
      ) : note ? (
        <small>{note}</small>
      ) : null}
    </Link>
  );
}

/** The reading failed and none was held: a later failure keeps the last one. */
const unread = (query: { data: unknown; error: unknown }) =>
  query.data === undefined && query.error !== null;

function AttentionCard({ libraryId, entry }: CardProps) {
  const query = useQuery(attentionSummaryQuery(libraryId));
  return (
    <UpkeepCard
      entry={entry}
      count={query.data?.reduce((sum, list) => sum + list.count, 0)}
      failed={unread(query)}
    />
  );
}

function MissingCard({ libraryId, entry }: CardProps) {
  const query = useInfiniteQuery(unavailableTracksQuery(libraryId));
  return (
    <UpkeepCard
      entry={entry}
      count={query.data?.pages[0]?.total}
      failed={unread(query)}
    />
  );
}

function QualityCard({ libraryId, entry }: CardProps) {
  const { t } = useI18n();
  // The analysis starts once a scan has ended, and moves the count for as long
  // as it works.
  const query = useQuery({
    ...qualitySummaryQuery(libraryId),
    refetchInterval: (query) =>
      analysisIsWorking(query.state.data?.analysis?.state)
        ? ANALYSIS_REFRESH_MS
        : false,
  });
  const summary = query.data;
  // With the analysis off, or no lossless file to measure, a zero would read
  // as a library checked and found clean.
  const idle = summary && (!summary.enabled || summary.lossless === 0);
  return (
    <UpkeepCard
      entry={entry}
      count={
        idle
          ? null
          : summary &&
            (summary.verdicts.find((entry) => entry.verdict === "lossy_source")
              ?.count ??
              0)
      }
      failed={unread(query)}
      note={
        !summary
          ? undefined
          : !summary.enabled
            ? t("quality.disabled")
            : summary.lossless === 0
              ? t("quality.noLossless")
              : t("quality.verdict.lossy_source")
      }
    />
  );
}

function DuplicatesCard({ libraryId, entry }: CardProps) {
  const query = useInfiniteQuery(duplicatesQuery(libraryId));
  return (
    <UpkeepCard
      entry={entry}
      count={query.data?.pages[0]?.total}
      failed={unread(query)}
    />
  );
}

/** What waits on somebody: a request to decide, a publication that stopped. */
function RequestsCard({ libraryId, entry }: CardProps) {
  const { t } = useI18n();
  const pending = useQuery(libraryJobsInStateQuery(libraryId, "pending"));
  const publishing = useQuery(libraryJobsInStateQuery(libraryId, "publishing"));
  return (
    <UpkeepCard
      entry={entry}
      count={
        pending.data && publishing.data
          ? pending.data.jobs.length +
            publishing.data.jobs.filter((job) => blocked(job)).length
          : undefined
      }
      more={Boolean(pending.data?.next_cursor)}
      failed={unread(pending) || unread(publishing)}
      note={t("jobs.toDecide")}
    />
  );
}

function MusicBrainzCard({ libraryId, entry }: CardProps) {
  const { t } = useI18n();
  const query = useQuery(enrichmentStatusQuery(libraryId));
  const status = query.data;
  const compared = status?.available && status.enabled;
  return (
    <UpkeepCard
      entry={entry}
      // The sure ones and the ones to check: both wait for a yes or a no. The
      // ones already accepted, whose turn has not come, do not. An artist is
      // never applied without being asked, so all of those found wait.
      count={
        status &&
        (compared
          ? status.albums.confident -
            status.albums.accepting +
            status.albums.pending +
            (status.artists?.pending ?? 0)
          : null)
      }
      failed={unread(query)}
      note={
        status
          ? t(compared ? "jobs.toDecide" : "overview.notCompared")
          : undefined
      }
    />
  );
}

/** The card of each page that has one, by the page's address. */
export const UPKEEP_CARDS: Partial<
  Record<ManageEntry["to"], (props: CardProps) => ReactNode>
> = {
  "/maintenance/attention": AttentionCard,
  "/maintenance/missing": MissingCard,
  "/maintenance/quality": QualityCard,
  "/maintenance/duplicates": DuplicatesCard,
  "/maintenance/requests": RequestsCard,
  "/maintenance/musicbrainz": MusicBrainzCard,
};
