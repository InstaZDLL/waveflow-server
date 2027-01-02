import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";

import {
  createPlaylist,
  currentUser,
  type PlaylistSummary,
  playlistCoverArtworkId,
} from "../../api";
import { playlistQuery, playlistsQuery } from "../../api/queries";
import { Icon } from "../../components/layout/icons";
import {
  EmptyState,
  Loading,
  PageHeader,
  useReload,
} from "../../components/layout/page-shell";
import { PlaylistImportPanel } from "../../components/playlists/playlist-import";
import { usePlaylistMenu } from "../../components/playlists/playlist-menu";
import { PlaylistTile } from "../../components/playlists/playlist-tile";
import { SmartPlaylistsSection } from "../../components/playlists/smart-playlists";
import { setLength } from "../../lib/mixes";
import { useLatestPress } from "../../player/latest-press";
import { usePlayer } from "../../player/player";
import { useI18n } from "../../state/i18n";

/**
 * The playlists: this account's own, then the public ones of others.
 *
 * Each is a tile, as the desktop application draws them: the cover the server
 * composes from the playlist's first albums, its name, and how much it holds.
 * A tile is counted rather than loaded and opens onto the playlist's own page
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
  // Shared with the smart playlists below: the last Play pressed on this
  // page wins, whichever section its card sits in.
  const latestPlay = useLatestPress();
  const { items: menu, dialog } = usePlaylistMenu({
    onError: setMutationError,
  });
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

  /** Reads the playlist's tracks, which a tile does not hold, and plays them. */
  async function play(playlist: PlaylistSummary) {
    setMutationError(null);
    const isLatest = latestPlay.press();
    player.prime();
    try {
      const full = await client.fetchQuery(playlistQuery(playlist.id));
      if (!isLatest()) return;
      if (full.songs.length) player.play(full.songs, 0);
    } catch {
      if (isLatest()) {
        setMutationError(t("playlists.loadError"));
      }
    }
  }

  if (!value) return <Loading error={error} />;
  // The list answers this account's playlists, then the public ones of every
  // other account (RFC-020). Only the first are this account's to change: the
  // server answers an edit of the others 404, so the page offers none.
  const me = currentUser()?.id;
  const own = value.filter((playlist) => playlist.owner_id === me);
  const others = value.filter((playlist) => playlist.owner_id !== me);

  const tile = (playlist: PlaylistSummary, mine: boolean) => (
    <PlaylistTile
      key={playlist.id}
      playlistId={playlist.id}
      name={playlist.name}
      detail={[
        t("common.tracks", { count: playlist.song_count }),
        playlist.duration_ms ? setLength(playlist.duration_ms, t) : null,
        mine ? null : t("playlists.by", { owner: playlist.owner_username }),
      ]
        .filter(Boolean)
        .join(" · ")}
      coverId={playlistCoverArtworkId(playlist)}
      // Its owner is shown at a glance which of them the others can see.
      badge={
        mine && playlist.public ? (
          <>
            <Icon name="shares" size={12} />
            <span className="visually-hidden">{t("playlists.public")}</span>
          </>
        ) : null
      }
      onPlay={() => void play(playlist)}
      playDisabled={!playlist.song_count}
      menu={menu(
        {
          id: playlist.id,
          name: playlist.name,
          public: playlist.public,
          songCount: playlist.song_count,
        },
        mine,
      )}
    />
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
        <ul className="grid playlist-grid">
          {own.map((playlist) => tile(playlist, true))}
        </ul>
      ) : (
        <EmptyState message={t("playlists.empty")} />
      )}
      {others.length ? (
        <section className="stack" aria-labelledby="other-playlists">
          <header>
            <h3 id="other-playlists">{t("playlists.others")}</h3>
            <p className="muted">{t("playlists.othersDetail")}</p>
          </header>
          <ul className="grid playlist-grid">
            {others.map((playlist) => tile(playlist, false))}
          </ul>
        </section>
      ) : null}
      {/* Rules rather than a track list, beside the ordinary ones (RFC-025). */}
      <SmartPlaylistsSection latestPlay={latestPlay} />
      {dialog}
    </section>
  );
}
