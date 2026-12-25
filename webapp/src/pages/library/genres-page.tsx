import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useMemo, useState } from "react";

import { genresQuery } from "../../api/queries";
import { ListRoom, useWindowed } from "../../components/catalog/windowed";
import { FilterField } from "../../components/layout/filter-field";
import { Icon } from "../../components/layout/icons";
import {
  EmptyState,
  Loading,
  PageHeader,
} from "../../components/layout/page-shell";
import { matches, normalizeFilter } from "../../lib/filter";
import { useI18n } from "../../state/i18n";
import { useScopeId } from "../../state/library-scope";

/**
 * The genres, each a label: a tile with a tag's mark, the genre's name and
 * how much is filed under it, as the desktop application draws them.
 *
 * The whole tile is the link to the genre's page, counts included, so the
 * target is the tile and not the few letters of a short name. A name too long
 * for its tile is cut with an ellipsis and kept whole in the link's title.
 */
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
    name: "genre-grid",
    count: shown.length,
    estimate: 66,
    overscan: 8,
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
        <ul className="genre-grid" ref={rows.list} {...rows.focus}>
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
                <Link
                  className="genre-tile"
                  to="/genres/$genre"
                  params={{ genre: genre.name }}
                  title={genre.name}
                >
                  <span className="genre-tile-mark" aria-hidden="true">
                    <Icon name="genres" size={18} />
                  </span>
                  <span className="genre-tile-copy">
                    <strong>{genre.name}</strong>
                    <span className="muted">
                      {t("common.tracks", { count: genre.song_count })}
                      {/* Apart, so a label too narrow for both counts drops
                          this one whole instead of cutting it mid-word. */}
                      <span className="genre-tile-albums">
                        {" · "}
                        {t("common.albums", { count: genre.album_count })}
                      </span>
                    </span>
                  </span>
                </Link>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
