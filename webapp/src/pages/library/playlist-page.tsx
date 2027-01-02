import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { useState } from "react";

import {
  currentUser,
  movePlaylistEntry,
  type Playlist,
  playlistCoverArtworkId,
  removePlaylistEntry,
  type Song,
  sessionGeneration,
} from "../../api";
import { playlistQuery } from "../../api/queries";
import { Artwork } from "../../components/artwork/artwork";
import { SongTable } from "../../components/catalog/song-table";
import { Icon } from "../../components/layout/icons";
import { Loading } from "../../components/layout/page-shell";
import { ActionMenu } from "../../components/menus/action-menu";
import { usePlaylistMenu } from "../../components/playlists/playlist-menu";
import { setLength } from "../../lib/mixes";
import { keepEdited } from "../../lib/playlist-edit";
import { usePlayer } from "../../player/player";
import { useI18n } from "../../state/i18n";

/**
 * One playlist and its tracks, opened from the list of playlists.
 *
 * Its head is the one the desktop application gives a playlist: the cover
 * composed from its first albums, in large, then what it is, its name, and
 * how much it holds. The list shows each playlist counted rather than loaded,
 * so the tracks of one are read here, when it is opened, and only its owner
 * is offered the controls that edit it: the server answers anyone else's edit
 * 404.
 */
export function PlaylistPage({ playlistId }: { playlistId: string }) {
  const { t } = useI18n();
  const player = usePlayer();
  const client = useQueryClient();
  const navigate = useNavigate();
  const [editing, setEditing] = useState(false);
  const [mutationError, setMutationError] = useState<string | null>(null);
  // What the last move did, for a reader who cannot see the row jump.
  const [notice, setNotice] = useState<string | null>(null);
  const { items: menu, dialog } = usePlaylistMenu({
    onError: setMutationError,
    onRemoved: () => navigate({ to: "/playlists" }),
  });
  const { data: playlist, error } = useQuery(playlistQuery(playlistId));

  if (!playlist) return <Loading error={error} />;
  const mine = playlist.owner_id === currentUser()?.id;
  const length = playlist.songs.reduce(
    (total, song) => total + song.duration_ms,
    0,
  );
  const coverId = playlistCoverArtworkId(playlist);

  /**
   * Moves the entry shown at `from` to `to`, naming the track the page
   * believes is there: a list edited elsewhere since it was read is refused
   * rather than having another entry moved, and re-read. The arrows and a
   * drag both come here, so both are one edit on the server.
   */
  async function move(current: Playlist, from: number, to: number) {
    const song = current.songs[from];
    if (!song || to < 0 || to >= current.songs.length) return;
    const done = await editEntry(
      () => movePlaylistEntry(current.id, from, to, song.id),
      "playlists.moveError",
    );
    if (done) {
      setNotice(t("playlists.moved", { title: song.title, position: to + 1 }));
    }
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
   * read again with it, since its count and its cover may have changed.
   * Answers whether the edit was made.
   */
  async function editEntry(
    edit: () => Promise<Playlist>,
    failure: "playlists.moveError" | "playlists.removeEntryError",
  ) {
    if (editing) return false;
    setEditing(true);
    setMutationError(null);
    setNotice(null);
    let done = true;
    // Whose edit this is: the answer is nobody else's to be shown.
    const session = sessionGeneration;
    try {
      // The edit answers the playlist as it now is: shown at once, so a
      // dropped row does not spring back while the list is read again.
      keepEdited(
        client,
        playlistQuery(playlistId).queryKey,
        await edit(),
        session === sessionGeneration,
      );
    } catch {
      done = false;
      setMutationError(t(failure));
    }
    try {
      await client.invalidateQueries({ queryKey: ["playlists"] });
    } finally {
      setEditing(false);
    }
    return done;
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

  const actions = menu(
    {
      id: playlist.id,
      name: playlist.name,
      public: playlist.public,
      songCount: playlist.songs.length,
    },
    mine,
  );

  return (
    <section className="album-page playlist-page">
      <header className="album-hero">
        {coverId ? (
          <Artwork
            artworkId={coverId}
            title={playlist.name}
            className="album-hero-ambient"
          />
        ) : null}
        <div className="album-hero-inner">
          <Artwork
            artworkId={coverId}
            title={playlist.name}
            className="album-hero-cover"
            placeholder={<Icon name="playlists" size={64} />}
          />
          <div className="album-hero-copy">
            <span className="album-type">{t("playlists.kind")}</span>
            <h2>{playlist.name}</h2>
            <p className="album-meta">
              {mine ? null : (
                <strong>
                  {t("playlists.by", { owner: playlist.owner_username })}
                </strong>
              )}
              <span>
                {t("common.tracks", { count: playlist.songs.length })}
              </span>
              {length ? <span>{setLength(length, t)}</span> : null}
            </p>
          </div>
        </div>
      </header>
      <div className="album-content">
        <div className="album-actions">
          <button
            type="button"
            className="album-play"
            disabled={playlist.songs.length === 0}
            onClick={() => player.play(playlist.songs, 0)}
          >
            <Icon name="play" size={20} filled />
            {t("playlists.play")}
          </button>
          <button
            type="button"
            className="album-enqueue"
            disabled={playlist.songs.length === 0}
            onClick={() => player.enqueue(playlist.songs)}
          >
            <Icon name="queue" size={18} />
            {t("card.queue")}
          </button>
          {actions.length ? (
            <ActionMenu
              label={t("playlists.actions", { name: playlist.name })}
              items={actions}
            />
          ) : null}
          <Link to="/playlists" className="muted playlist-back">
            {t("playlists.back")}
          </Link>
        </div>
        {mutationError ? <p className="error">{mutationError}</p> : null}
        <p className="visually-hidden playlist-notice" role="status">
          {notice}
        </p>
        {playlist.songs.length ? (
          <SongTable
            // A table per playlist: how far one was scrolled into says nothing
            // about the next one opened.
            key={playlist.id}
            songs={playlist.songs}
            rowActions={mine ? entryActions : undefined}
            reorder={
              mine
                ? {
                    disabled: editing,
                    onMove: (from, to) => void move(playlist, from, to),
                  }
                : undefined
            }
          />
        ) : (
          <p className="muted">{t("playlists.emptyOne")}</p>
        )}
      </div>
      {dialog}
    </section>
  );
}
