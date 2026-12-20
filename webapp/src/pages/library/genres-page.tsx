import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useMemo, useState } from "react";

import { genresQuery } from "../../api/queries";
import { ListRoom, useWindowed } from "../../components/catalog/windowed";
import { FilterField } from "../../components/layout/filter-field";
import {
  EmptyState,
  Loading,
  PageHeader,
} from "../../components/layout/page-shell";
import { matches, normalizeFilter } from "../../lib/filter";
import { useI18n } from "../../state/i18n";
import { useScopeId } from "../../state/library-scope";

export function GenresPage() {
  const { t } = useI18n();
  const [filter, setFilter] = useState("");
  const scope = useScopeId();
  const { data: value, error } = useQuery(genresQuery(scope));
  const needle = normalizeFilter(filter);
  const shown = useMemo(
    () =>
      !value || !needle
        ? (value ?? [])
        : value.filter((genre) => matches(genre.name, needle)),
    [value, needle],
  );
  const rows = useWindowed<HTMLUListElement>({
    name: "genre-list",
    count: shown.length,
    estimate: 49,
    overscan: 10,
  });
  if (!value) return <Loading error={error} />;
  return (
    <section>
      <PageHeader
        kicker={t("nav.group.library")}
        title={t("nav.genres")}
        detail={
          needle
            ? t("browse.matches", { count: shown.length, total: value.length })
            : t("genres.detail", { count: value.length })
        }
      >
        <FilterField
          label={t("browse.filterGenres")}
          value={filter}
          onChange={setFilter}
        />
      </PageHeader>
      {value.length === 0 ? (
        <EmptyState message={t("genres.empty")} />
      ) : shown.length === 0 ? (
        <EmptyState message={t("browse.noMatch")} />
      ) : (
        <ul className="list genre-list" ref={rows.list} {...rows.focus}>
          {rows.entries.map((entry) => {
            if (entry.kind === "room") {
              return <ListRoom key={entry.key} height={entry.height} />;
            }
            const genre = shown[entry.index];
            return (
              <li
                key={genre.name}
                {...rows.item(entry)}
                aria-setsize={rows.windowed ? shown.length : undefined}
                aria-posinset={rows.windowed ? entry.index + 1 : undefined}
              >
                <Link to="/genres/$genre" params={{ genre: genre.name }}>
                  <strong>{genre.name}</strong>
                </Link>
                <span className="muted">
                  {t("common.tracks", { count: genre.song_count })} ·{" "}
                  {t("common.albums", { count: genre.album_count })}
                </span>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
