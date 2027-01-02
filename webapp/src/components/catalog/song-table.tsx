import { useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { type ReactNode, useState } from "react";

import { formatDuration, type Song, setFavorite, setRating } from "../../api";
import { creditedArtists } from "../../lib/artist-credits";
import { usePlayer } from "../../player/player";
import { useI18n } from "../../state/i18n";
import { Artwork } from "../artwork/artwork";
import { Icon } from "../layout/icons";
import { useTrackMenu } from "../menus/track-menu";
import { type RowReorder, useRowReorder } from "./row-reorder";
import { TableRoom, useWindowed } from "./windowed";

const RATING_STARS = [1, 2, 3, 4, 5];

/**
 * A track's artists, each a link to its own page.
 *
 * A track credited to two artists ("Bleu Soleil, LUIZA") names two pages, so
 * the structured list is what is linked, in tag order, rather than the display
 * string. Where the list is empty, the primary credit still links if it has an
 * id, and an artist the catalogue does not know stays plain text.
 */
function ArtistLinks({ song }: { song: Song }) {
  const credited = creditedArtists(song);
  if (credited.length === 0) return <>{song.artist}</>;
  return (
    <>
      {credited.map((artist, index) => (
        <span key={artist.id}>
          {index > 0 ? ", " : null}
          <Link to="/artists/$artistId" params={{ artistId: artist.id }}>
            {artist.name}
          </Link>
        </span>
      ))}
    </>
  );
}

/**
 * What a dragged row carries: the track ids, as JSON. A type of its own, so a
 * folder takes a drop from a song row and nothing else.
 */
export const TRACK_DRAG_TYPE = "application/x-waveflow-tracks";

/**
 * Five stars, where clicking the star already set clears the rating — the
 * server spells that `rating: 0`, and without it a rating could be changed but
 * never taken back.
 *
 * The radio group is the accessible shape for "exactly one of five", and it
 * gives arrow-key selection for free. Each group needs a `name` unique to the
 * row, or every rating on a page would belong to one group.
 */
function StarRating({
  label,
  value,
  name,
  onRate,
}: {
  label: string;
  value: number;
  name: string;
  onRate: (rating: number) => void;
}) {
  const { t } = useI18n();
  return (
    <fieldset className="rating" aria-label={label}>
      {RATING_STARS.map((star) => (
        <label key={star} className={star <= value ? "on" : undefined}>
          <input
            type="radio"
            name={name}
            checked={star === value}
            aria-label={t("rating.stars", { count: star })}
            onChange={() => onRate(star)}
            onClick={() => star === value && onRate(0)}
          />
          <span aria-hidden="true">★</span>
        </label>
      ))}
    </fieldset>
  );
}

/**
 * Rows a person picks to act on together: a checkbox at the head of each row.
 * `onSelect` is told the row's position and whether Shift was held, so the
 * owner of the selection can take the range from the last row picked.
 */
export type RowSelection = {
  selected: ReadonlySet<string>;
  onSelect: (position: number, extend: boolean) => void;
};

/**
 * A track's number belongs to its sleeve, so it is only meaningful where the
 * sleeve is on screen. Everywhere else — favourites, a playlist, a genre, a
 * history, a draw, a search — the number that means something is the row's
 * place in the list being shown, which is why that is the default.
 */
export function SongTable({
  songs,
  numbering = "position",
  variant = "default",
  draggableRows = false,
  rowActions,
  selection,
  reorder,
}: {
  songs: Song[];
  numbering?: "track" | "position";
  variant?: "default" | "album";
  /**
   * Rows may be dragged onto a filed folder. Only where filing is offered:
   * a row that drags anywhere else is a gesture that does nothing.
   */
  draggableRows?: boolean;
  /**
   * Controls of the list's own, at the end of a row: a playlist's owner moves
   * or removes an entry there. Given the row's position, because a list may
   * hold one track twice and the position is the only name a copy has.
   */
  rowActions?: (song: Song, position: number, count: number) => ReactNode;
  /**
   * Rows may be picked to act on together. A dragged row that is picked
   * carries every picked row with it, in the list's order.
   */
  selection?: RowSelection;
  /**
   * Rows may be dragged to another place in this list: a playlist's owner
   * reorders it so. Instead of `draggableRows`, not with it — a row is
   * dragged to one kind of place.
   */
  reorder?: RowReorder;
}) {
  const player = usePlayer();
  const { t } = useI18n();
  // The two maps below are an optimistic overlay, and they live exactly as long
  // as this table does. That was enough while every screen re-read on mount: the
  // server's answer replaced them on the way back. Against a cache it is not —
  // the overlay dies with the component and the held list still carries the old
  // `starred_at`, so a star would un-tick itself on the next visit.
  //
  // Everything is invalidated after a mutation, for the reason a correction is:
  // a song appears in albums, genres, search, history, favourites, playlists and
  // the queue, and a list of the caches that could be wrong is a list with one
  // missing from it.
  const client = useQueryClient();
  /**
   * Everything the mutation could have made wrong, **except the draw**.
   *
   * This table is rendered on the shuffle page too, and that query is the one
   * question here deliberately kept out of the cache: invalidating it would
   * re-ask the server for a *different* sample, so starring a track pulled the
   * list out from under the hand that starred it — and took the track with it.
   * A star says something about one song and nothing about which songs were
   * drawn.
   */
  const reloadAffected = () =>
    client.invalidateQueries({
      predicate: (query) => query.queryKey[0] !== "random-songs",
    });
  const [stars, setStars] = useState<Record<string, boolean>>({});
  const [ratings, setRatings] = useState<Record<string, number>>({});
  const { rowProps, menu, openFrom, openedFrom } = useTrackMenu();
  // A row is some forty elements — five rating radios, links, a cover, the
  // row's own controls — so a long list draws the rows on screen and leaves
  // room for the rest: nine hundred tracks drawn whole were 36,000 elements,
  // and every star clicked rebuilt them all.
  const rows = useWindowed<HTMLTableSectionElement>({
    name: variant === "album" ? "album-songs" : "songs",
    count: songs.length,
    estimate: 61,
    overscan: 10,
  });
  // The header is a row too, and the first one.
  const headed = variant === "album" ? 1 : 0;
  // Number, title, duration and marks; the artists where the sleeve is not
  // on screen, and the checkbox where rows are picked.
  const columns = 4 + (variant === "default" ? 1 : 0) + (selection ? 1 : 0);
  async function toggleStar(song: Song) {
    const on = !(stars[song.id] ?? song.starred_at !== null);
    setStars((previous) => ({ ...previous, [song.id]: on }));
    try {
      await setFavorite("track", song.id, on);
      await reloadAffected();
    } catch {
      setStars((previous) => ({ ...previous, [song.id]: !on }));
    }
  }

  async function rate(song: Song, rating: number) {
    const previous = ratings[song.id] ?? song.user_rating ?? 0;
    setRatings((current) => ({ ...current, [song.id]: rating }));
    try {
      await setRating("track", song.id, rating);
      await reloadAffected();
    } catch {
      setRatings((current) => ({ ...current, [song.id]: previous }));
    }
  }

  // A playlist can hold the same track twice, so the track id alone does not
  // name a row: each copy is told apart by how many came before it.
  const seen = new Map<string, number>();
  const rowIds = songs.map((song) => {
    const copy = seen.get(song.id) ?? 0;
    seen.set(song.id, copy + 1);
    return `${song.id}#${copy}`;
  });
  const dragging = useRowReorder(reorder, rowIds);

  return (
    <div className="songs-scroll">
      <table
        className={`songs${variant === "album" ? " album-songs" : ""}${reorder ? " reorderable" : ""}${selection ? " picking" : ""}${rows.windowed ? " windowed" : ""}`}
        // Rows left out are still rows of the table: it says how many it
        // has, and each drawn one which it is.
        aria-rowcount={rows.windowed ? songs.length + headed : undefined}
      >
        {variant === "album" ? (
          <thead>
            <tr>
              <th scope="col" className="index">
                #
              </th>
              <th scope="col">{t("album.title")}</th>
              <th scope="col" className="album-duration-heading">
                {t("album.duration")}
              </th>
              <th scope="col" className="album-actions-heading">
                {t("album.trackActions")}
              </th>
            </tr>
          </thead>
        ) : null}
        <tbody ref={rows.list} {...rows.focus}>
          {rows.entries.map((entry) => {
            if (entry.kind === "room") {
              return (
                <TableRoom
                  key={entry.key}
                  height={entry.height}
                  columns={columns}
                />
              );
            }
            const position = entry.index;
            const song = songs[position];
            const starred = stars[song.id] ?? song.starred_at !== null;
            const active = player.current?.id === song.id;
            const picked = selection?.selected.has(song.id) ?? false;
            const moving = dragging.rowProps(position);
            const rowClass =
              [
                active ? "active" : "",
                picked ? "selected" : "",
                moving.className,
              ]
                .filter(Boolean)
                .join(" ") || undefined;
            return (
              <tr
                key={rowIds[position]}
                aria-rowindex={
                  rows.windowed ? position + 1 + headed : undefined
                }
                {...rows.item(entry)}
                {...rowProps(songs, position)}
                draggable={draggableRows || undefined}
                onDragStart={
                  draggableRows
                    ? (event) => {
                        // A picked row takes the others with it; an unpicked
                        // one goes alone, as it did before rows could be picked.
                        const ids = picked
                          ? songs
                              .filter((entry) =>
                                selection?.selected.has(entry.id),
                              )
                              .map((entry) => entry.id)
                          : [song.id];
                        event.dataTransfer.effectAllowed = "move";
                        event.dataTransfer.setData(
                          TRACK_DRAG_TYPE,
                          JSON.stringify([...new Set(ids)]),
                        );
                        event.dataTransfer.setData(
                          "text/plain",
                          ids.length > 1
                            ? t("selection.count", { count: ids.length })
                            : song.title,
                        );
                      }
                    : undefined
                }
                {...moving}
                className={rowClass}
              >
                {selection ? (
                  <td className="song-pick">
                    <input
                      type="checkbox"
                      checked={picked}
                      aria-label={t("selection.select", { title: song.title })}
                      // Shift is read from the click: `onChange` carries no
                      // modifier, and the range is what Shift means here.
                      onClick={(event) =>
                        selection.onSelect(position, event.shiftKey)
                      }
                      onChange={() => undefined}
                    />
                  </td>
                ) : null}
                <td className="index">
                  {reorder ? (
                    // For a pointer: the list's own controls move the row
                    // from a keyboard, and say so to a screen reader.
                    <span
                      className="row-grip"
                      title={t("playlists.drag")}
                      aria-hidden="true"
                      {...dragging.gripProps(position)}
                    >
                      <Icon name="grip" size={16} />
                    </span>
                  ) : null}
                  <span className="row-number">
                    {numbering === "track"
                      ? (song.track ?? position + 1)
                      : position + 1}
                  </span>
                </td>
                <td>
                  <button
                    type="button"
                    className="link song-title"
                    onClick={() => player.play(songs, position)}
                  >
                    {variant === "default" ? (
                      <Artwork
                        artworkId={song.artwork_hash}
                        title={song.title}
                        className="song-cover"
                      />
                    ) : null}
                    <span>
                      {song.title}
                      <small>
                        {variant === "album" ? song.artist : song.album}
                      </small>
                      {
                        // One row for the recording, whatever number of
                        // files hold it (RFC-036 decision 6): the mark says
                        // there are others, and Properties lists them.
                        (song.version_count ?? 1) > 1 ? (
                          <small className="version-mark">
                            {t("versions.mark", {
                              count: song.version_count ?? 1,
                            })}
                          </small>
                        ) : null
                      }
                    </span>
                  </button>
                </td>
                {variant === "default" ? (
                  <td className="muted song-artists">
                    <ArtistLinks song={song} />
                  </td>
                ) : null}
                <td className="muted song-duration">
                  {formatDuration(song.duration_ms)}
                </td>
                <td className="song-marks">
                  <div>
                    <StarRating
                      label={`${t("rating.label")}: ${song.title}`}
                      name={`rating-${rowIds[position]}`}
                      value={ratings[song.id] ?? song.user_rating ?? 0}
                      onRate={(rating) => void rate(song, rating)}
                    />
                    <button
                      type="button"
                      className="star"
                      onClick={() => void toggleStar(song)}
                      aria-label={`${
                        starred ? t("favourites.remove") : t("favourites.add")
                      }: ${song.title}`}
                      aria-pressed={starred}
                    >
                      <Icon name="heart" size={16} filled={starred} />
                    </button>
                    {/* The row's one menu: everything else that can be done
                        with the track, the tag editor included for those who
                        may correct. It is the menu a right click opens, given
                        a button so that it can be found. */}
                    <button
                      type="button"
                      className="row-action row-menu"
                      aria-label={t("trackMenu.label", { title: song.title })}
                      aria-haspopup="menu"
                      aria-expanded={openedFrom(songs, position)}
                      onClick={(event) =>
                        openFrom(songs, position, event.currentTarget)
                      }
                    >
                      <Icon name="more" size={16} />
                    </button>
                    {rowActions?.(song, position, songs.length)}
                  </div>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {menu}
    </div>
  );
}
