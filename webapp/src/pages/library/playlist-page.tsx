import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";

import {
  currentUser,
  movePlaylistEntry,
  type Playlist,
  removePlaylistEntry,
  type Song,
} from "../../api";
import { playlistQuery } from "../../api/queries";
import { PlaySetActions } from "../../components/catalog/play-set-actions";
import { SongTable } from "../../components/catalog/song-table";
import { Icon } from "../../components/layout/icons";
import { Loading, PageHeader } from "../../components/layout/page-shell";
import { setLength } from "../../lib/mixes";
import { useI18n } from "../../state/i18n";

/**
 * One playlist and its tracks, opened from the list of playlists.
 *
 * The list shows each playlist counted rather than loaded, so the tracks of
 * one are read here, when it is opened, and only its owner is offered the
 * controls that edit it: the server answers anyone else's edit 404.
 */
export function PlaylistPage({ playlistId }: { playlistId: string }) {
  const { t } = useI18n();
  const client = useQueryClient();
  const [editing, setEditing] = useState(false);
  const [mutationError, setMutationError] = useState<string | null>(null);
  const { data: playlist, error } = useQuery(playlistQuery(playlistId));

  if (!playlist) return <Loading error={error} />;
  const mine = playlist.owner_id === currentUser()?.id;
  const length = playlist.songs.reduce(
    (total, song) => total + song.duration_ms,
    0,
  );

  /**
   * Moves the entry shown at `from` to `to`, naming the track the page
   * believes is there: a list edited elsewhere since it was read is refused
   * rather than having another entry moved, and re-read.
   */
  async function move(current: Playlist, from: number, to: number) {
    const song = current.songs[from];
    if (!song || to < 0 || to >= current.songs.length) return;
    await editEntry(
      () => movePlaylistEntry(current.id, from, to, song.id),
      "playlists.moveError",
    );
  }

  /** Removes the entry shown at `position`, guarded like a move. */
  async function removeEntry(current: Playlist, position: number) {
    const song = current.songs[position];
    if (!song) return;
    await editEntry(
      () => removePlaylistEntry(current.id, position, song.id),
      "playlists.removeEntryError",
    );
  }

  /**
   * One entry edit at a time, the controls held until the list is read
   * again: a second click sent before the first edit's answer came back
   * would name positions in a list that no longer exists. The listing is
   * read again with it, since its count may have changed.
   */
  async function editEntry(
    edit: () => Promise<unknown>,
    failure: "playlists.moveError" | "playlists.removeEntryError",
  ) {
    if (editing) return;
    setEditing(true);
    setMutationError(null);
    try {
      await edit();
    } catch {
      setMutationError(t(failure));
    }
    try {
      await client.invalidateQueries({ queryKey: ["playlists"] });
    } finally {
      setEditing(false);
    }
  }

  const entryActions = (song: Song, position: number, count: number) => (
    <span className="playlist-entry-actions">
      <button
        type="button"
        className="row-action"
        disabled={editing || position === 0}
        onClick={() => void move(playlist, position, position - 1)}
        aria-label={t("playlists.moveUp", { title: song.title })}
        title={t("playlists.moveUp", { title: song.title })}
      >
        <span aria-hidden="true">↑</span>
      </button>
      <button
        type="button"
        className="row-action"
        disabled={editing || position === count - 1}
        onClick={() => void move(playlist, position, position + 1)}
        aria-label={t("playlists.moveDown", { title: song.title })}
        title={t("playlists.moveDown", { title: song.title })}
      >
        <span aria-hidden="true">↓</span>
      </button>
      <button
        type="button"
        className="row-action"
        disabled={editing}
        onClick={() => void removeEntry(playlist, position)}
        aria-label={t("playlists.removeEntry", { title: song.title })}
        title={t("playlists.removeEntry", { title: song.title })}
      >
        <Icon name="close" size={16} />
      </button>
    </span>
  );

  return (
    <section>
      <p>
        <Link to="/playlists" className="muted">
          {t("playlists.back")}
        </Link>
      </p>
      <PageHeader
        kicker={t("nav.playlists")}
        title={playlist.name}
        detail={[
          t("common.tracks", { count: playlist.songs.length }),
          length ? setLength(length, t) : null,
          mine ? null : t("playlists.by", { owner: playlist.owner_username }),
        ]
          .filter(Boolean)
          .join(" · ")}
      >
        <PlaySetActions songs={playlist.songs} />
      </PageHeader>
      {mutationError ? <p className="error">{mutationError}</p> : null}
      {playlist.songs.length ? (
        <SongTable
          // A table per playlist: how far one was scrolled into says nothing
          // about the next one opened.
          key={playlist.id}
          songs={playlist.songs}
          rowActions={mine ? entryActions : undefined}
        />
      ) : (
        <p className="muted">{t("playlists.emptyOne")}</p>
      )}
    </section>
  );
}
