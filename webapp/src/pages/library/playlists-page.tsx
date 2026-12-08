import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { type FormEvent, useEffect, useRef, useState } from "react";

import {
  appendToPlaylist,
  createPlaylist,
  currentUser,
  deletePlaylist,
  type PlaylistSummary,
  setPlaylistPublic,
} from "../../api";
import { playlistQuery, playlistsQuery } from "../../api/queries";
import {
  EmptyState,
  Loading,
  PageHeader,
  useReload,
} from "../../components/layout/page-shell";
import {
  downloadPlaylist,
  PlaylistImportPanel,
} from "../../components/playlists/playlist-import";
import { SmartPlaylistsSection } from "../../components/playlists/smart-playlists";
import { setLength } from "../../lib/mixes";
import { usePlayer } from "../../player/player";
import { useI18n } from "../../state/i18n";

/**
 * The playlists: this account's own, then the public ones of others.
 *
 * Each is a card, counted rather than loaded, and opens onto its own page
 * with its tracks. Every playlist drawn here in full, a table each, was some
 * 100,000 elements for an account with a few long ones, and the page froze
 * for seconds each time it was opened.
 */
export function PlaylistsPage() {
  const player = usePlayer();
  const { t } = useI18n();
  const reload = useReload(playlistsQuery().queryKey);
  const client = useQueryClient();
  const [name, setName] = useState("");
  const [mutationError, setMutationError] = useState<string | null>(null);
  // The latest Play pressed: a card's tracks are read first, and a slower
  // answer for an earlier press must not replace the queue a later one set.
  // Leaving the page drops a press still waiting, for the same reason: the
  // listener may have started something else by the time it answers.
  const latestPlay = useRef(0);
  useEffect(
    () => () => {
      latestPlay.current += 1;
    },
    [],
  );
  const { data: value, error } = useQuery(playlistsQuery());

  async function create(event: FormEvent) {
    event.preventDefault();
    setMutationError(null);
    try {
      await createPlaylist(name);
      setName("");
      reload();
    } catch {
      setMutationError(t("playlists.createError"));
    }
  }

  /** Reads the playlist's tracks, which a card does not hold, and plays them. */
  async function play(playlist: PlaylistSummary) {
    setMutationError(null);
    const press = ++latestPlay.current;
    player.prime();
    try {
      const full = await client.fetchQuery(playlistQuery(playlist.id));
      if (press !== latestPlay.current) return;
      if (full.songs.length) player.play(full.songs, 0);
    } catch {
      if (press === latestPlay.current) {
        setMutationError(t("playlists.loadError"));
      }
    }
  }

  async function addQueue(playlist: PlaylistSummary) {
    if (!player.queue.length) return;
    setMutationError(null);
    try {
      await appendToPlaylist(
        playlist.id,
        player.queue.map((song) => song.id),
      );
      reload();
    } catch {
      setMutationError(t("playlists.queueError"));
    }
  }

  async function removePlaylist(id: string) {
    setMutationError(null);
    try {
      await deletePlaylist(id);
      reload();
    } catch {
      setMutationError(t("playlists.deleteError"));
    }
  }

  async function publish(playlist: PlaylistSummary, isPublic: boolean) {
    setMutationError(null);
    try {
      await setPlaylistPublic(playlist.id, isPublic);
      reload();
    } catch {
      setMutationError(t("playlists.publicError"));
    }
  }

  async function save(playlist: PlaylistSummary) {
    setMutationError(null);
    try {
      await downloadPlaylist(playlist.id, playlist.name);
    } catch {
      setMutationError(t("playlists.exportError"));
    }
  }

  if (!value) return <Loading error={error} />;
  // The list answers this account's playlists, then the public ones of every
  // other account (RFC-020). Only the first are this account's to change: the
  // server answers an edit of the others 404, so the page offers none.
  const me = currentUser()?.id;
  const own = value.filter((playlist) => playlist.owner_id === me);
  const others = value.filter((playlist) => playlist.owner_id !== me);

  const card = (playlist: PlaylistSummary, mine: boolean) => (
    <article className="collection" key={playlist.id}>
      <header className="collection-header">
        <div>
          <h3>
            <Link
              to="/playlists/$playlistId"
              params={{ playlistId: playlist.id }}
            >
              {playlist.name}
            </Link>
          </h3>
          <span className="muted">
            {t("common.tracks", { count: playlist.song_count })}
            {playlist.duration_ms
              ? ` · ${setLength(playlist.duration_ms, t)}`
              : ""}
            {mine
              ? null
              : ` · ${t("playlists.by", { owner: playlist.owner_username })}`}
          </span>
        </div>
        <div className="actions">
          <Link
            to="/playlists/$playlistId"
            params={{ playlistId: playlist.id }}
            className="collection-open"
            aria-label={t("playlists.open", { name: playlist.name })}
          >
            {t("playlists.openShort")}
          </Link>
          <button
            type="button"
            onClick={() => void play(playlist)}
            disabled={!playlist.song_count}
          >
            {t("playlists.play")}
          </button>
          {mine ? (
            <button
              type="button"
              onClick={() => void addQueue(playlist)}
              disabled={!player.queue.length}
            >
              {t("playlists.addQueue")}
            </button>
          ) : null}
          <button
            type="button"
            onClick={() => void save(playlist)}
            disabled={!playlist.song_count}
          >
            {t("playlists.export")}
          </button>
          {mine ? (
            <>
              <label className="checkbox-label">
                <input
                  type="checkbox"
                  checked={playlist.public}
                  onChange={(event) =>
                    void publish(playlist, event.target.checked)
                  }
                />
                {t("playlists.public")}
              </label>
              <button
                type="button"
                className="danger"
                onClick={() => void removePlaylist(playlist.id)}
              >
                {t("common.delete")}
              </button>
            </>
          ) : null}
        </div>
      </header>
      {playlist.song_count ? null : (
        <p className="muted">{t("playlists.emptyOne")}</p>
      )}
    </article>
  );

  return (
    <section>
      <PageHeader
        kicker={t("nav.group.library")}
        title={t("nav.playlists")}
        detail={t("playlists.detail", { count: own.length })}
      />
      <form className="inline-form" onSubmit={(event) => void create(event)}>
        <input
          value={name}
          onChange={(event) => setName(event.target.value)}
          placeholder={t("playlists.newName")}
          aria-label={t("playlists.newName")}
          required
        />
        <button type="submit">{t("playlists.create")}</button>
      </form>
      <PlaylistImportPanel onImported={reload} />
      {mutationError ? <p className="error">{mutationError}</p> : null}
      {own.length ? (
        <div className="stack">
          {own.map((playlist) => card(playlist, true))}
        </div>
      ) : (
        <EmptyState message={t("playlists.empty")} />
      )}
      {others.length ? (
        <section className="stack" aria-labelledby="other-playlists">
          <header>
            <h3 id="other-playlists">{t("playlists.others")}</h3>
            <p className="muted">{t("playlists.othersDetail")}</p>
          </header>
          {others.map((playlist) => card(playlist, false))}
        </section>
      ) : null}
      {/* Rules rather than a track list, beside the ordinary ones (RFC-025). */}
      <SmartPlaylistsSection />
    </section>
  );
}
