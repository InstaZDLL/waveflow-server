import { useQuery } from "@tanstack/react-query";
import { historyTracksQuery } from "../../api/queries";
import { PlaySetActions } from "../../components/catalog/play-set-actions";
import { SongTable } from "../../components/catalog/song-table";
import {
  EmptyState,
  Loading,
  PageHeader,
} from "../../components/layout/page-shell";
import { useI18n } from "../../state/i18n";

/**
 * How many distinct tracks the recently-played screen resolves.
 *
 * `GET /history` answers plays, not songs, so the tracks are read by id after
 * it. The window of 200 plays is wide so that a session spent replaying one
 * album still reaches back past it; what is shown is capped, because nobody
 * reads such a list to the bottom.
 */
const HISTORY_TRACKS = 50;

export function HistoryPage() {
  const { t } = useI18n();
  const { data: value, error } = useQuery(historyTracksQuery(HISTORY_TRACKS));
  if (!value) return <Loading error={error} />;
  return (
    <section>
      <PageHeader
        kicker={t("nav.group.library")}
        title={t("nav.history")}
        detail={t("history.detail", { count: value.length })}
      >
        {value.length ? <PlaySetActions songs={value} /> : null}
      </PageHeader>
      {value.length ? (
        <SongTable songs={value} />
      ) : (
        <EmptyState message={t("history.empty")} />
      )}
    </section>
  );
}
