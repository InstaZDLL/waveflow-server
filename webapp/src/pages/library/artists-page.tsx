import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useMemo, useState } from "react";

import { artistsQuery } from "../../api/queries";
import { Artwork } from "../../components/artwork/artwork";
import {
  type MusicSet,
  useSetActions,
} from "../../components/catalog/set-actions";
import { ListRoom, useWindowed } from "../../components/catalog/windowed";
import { FilterField } from "../../components/layout/filter-field";
import { Icon } from "../../components/layout/icons";
import {
  EmptyState,
  Loading,
  PageHeader,
} from "../../components/layout/page-shell";
import { useSetMenu } from "../../components/menus/set-menu";
import { matches, normalizeFilter } from "../../lib/filter";
import { useI18n } from "../../state/i18n";
import { useScopeId } from "../../state/library-scope";

export function ArtistsPage() {
  const { t } = useI18n();
  const [filter, setFilter] = useState("");
  const actions = useSetActions();
  const { tileProps, menu } = useSetMenu(actions);
  const scope = useScopeId();
  const { data: value, error } = useQuery(artistsQuery(scope));
  const needle = normalizeFilter(filter);
  // `/api/v2/artists` takes no `sort`, unlike `/albums`: the one order the
  // server offers is alphabetical, so this page filters and does not sort.
  const shown = useMemo(
    () =>
      !value || !needle
        ? (value ?? [])
        : value.filter((artist) => matches(artist.name, needle)),
    [value, needle],
  );
  const rows = useWindowed<HTMLUListElement>({
    name: "artist-list",
    count: shown.length,
    // A row of portrait cards, not a row of text: fewer of them are a
    // screen, so fewer are drawn either side of it.
    estimate: 210,
    overscan: 3,
  });
  if (!value) return <Loading error={error} />;
  if (value.length === 0)
    return <p className="muted">{t("common.noArtists")}</p>;
  return (
    <section>
      <PageHeader
        kicker={t("nav.group.library")}
        title={t("nav.artists")}
        detail={
          needle
            ? t("browse.matches", { count: shown.length, total: value.length })
            : t("artists.detail", { count: value.length })
        }
      >
        <FilterField
          label={t("browse.filterArtists")}
          value={filter}
          onChange={setFilter}
        />
      </PageHeader>
      {needle && shown.length === 0 ? (
        <EmptyState message={t("browse.noMatch")} />
      ) : null}
      {actions.notice ? (
        <p className="error" role="alert">
          {t(actions.notice)}
        </p>
      ) : null}
      <ul
        className="list artist-list artist-grid"
        ref={rows.list}
        {...rows.focus}
      >
        {rows.entries.map((entry) => {
          if (entry.kind === "room") {
            return <ListRoom key={entry.key} height={entry.height} />;
          }
          const artist = shown[entry.index];
          const set: MusicSet = {
            kind: "artist",
            id: artist.id,
            title: artist.name,
          };
          return (
            <li
              key={artist.id}
              {...rows.item(entry)}
              {...tileProps(set)}
              aria-setsize={rows.windowed ? shown.length : undefined}
              aria-posinset={rows.windowed ? entry.index + 1 : undefined}
            >
              <Link to="/artists/$artistId" params={{ artistId: artist.id }}>
                <Artwork
                  artworkId={artist.artwork_hash}
                  title={artist.name}
                  className="artist-avatar"
                />
                <strong>{artist.name}</strong>
              </Link>
              <span className="muted">
                {t("common.albums", { count: artist.album_count })}
              </span>
              <div className="card-actions">
                <button
                  type="button"
                  className="card-action"
                  aria-label={`${t("card.addToPlaylist")}: ${artist.name}`}
                  title={t("card.addToPlaylist")}
                  onClick={() => actions.addToPlaylist(set)}
                >
                  <Icon name="addToPlaylist" size={16} />
                </button>
              </div>
            </li>
          );
        })}
      </ul>
      {menu}
    </section>
  );
}
