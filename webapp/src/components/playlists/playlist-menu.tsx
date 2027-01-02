import { useQueryClient } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";

import {
  appendToPlaylist,
  deletePlaylist,
  renamePlaylist,
  sessionGeneration,
  setPlaylistPublic,
} from "../../api";
import { playlistQuery, playlistsQuery } from "../../api/queries";
import { keepEdited } from "../../lib/playlist-edit";
import { type MenuPlaylist, playlistMenuItems } from "../../lib/playlist-menu";
import { usePlayer } from "../../player/player";
import { type TranslationKey, useI18n } from "../../state/i18n";
import type { ActionMenuItem } from "../menus/action-menu";
import { downloadPlaylist } from "./playlist-import";
import { RenamePlaylist } from "./rename-playlist";

/** The last rename of each playlist, while it is being written. */
const renames = new Map<string, Promise<void>>();

/**
 * How long a rename is waited for. Without an end, one whose connection died
 * would hold every later one of the same playlist behind it.
 */
const RENAME_TIMEOUT_MS = 30_000;

/**
 * The menu's entries wired to the server, for the two screens that show one:
 * the list of playlists and a playlist's own page. `dialog` is the window one
 * of them opens, for the screen to draw.
 *
 * `onError` is told what failed, in the listener's language, and `null` when
 * an action starts, so a message does not outlive the attempt it was about.
 * Everything under the `playlists` key is read again after a change: the
 * listing and the playlist opened from it.
 */
export function usePlaylistMenu({
  onError,
  onRemoved,
}: {
  onError: (message: string | null) => void;
  /**
   * Told once a playlist is gone, for a page that was showing it: the page
   * leaves, and what follows waits for it to have left.
   */
  onRemoved?: (id: string) => Promise<void> | void;
}): {
  items: (
    playlist: MenuPlaylist,
    mine: boolean,
    play?: () => void,
  ) => ActionMenuItem[];
  dialog: ReactNode;
} {
  const { t } = useI18n();
  const player = usePlayer();
  const client = useQueryClient();
  const [renaming, setRenaming] = useState<{
    playlist: MenuPlaylist;
    /** Opened while another name was being written: its own may be gone. */
    raced: boolean;
  } | null>(null);

  async function attempt(
    action: () => Promise<unknown>,
    failure: TranslationKey,
  ) {
    onError(null);
    try {
      await action();
    } catch {
      onError(t(failure));
      return false;
    }
    return true;
  }
  const reload = () => client.invalidateQueries({ queryKey: ["playlists"] });

  /**
   * Writes the new name and shows it at once, in the listing and on the page
   * of the playlist, before either is read again: the window closes on it.
   *
   * After the one still being written for the same playlist, whose window was
   * closed on it: sent together, the older could be the one that stays.
   */
  function rename(
    { playlist, raced }: NonNullable<typeof renaming>,
    name: string,
  ) {
    const { id } = playlist;
    onError(null);
    const session = sessionGeneration;
    const before = renames.get(id);
    // The name the window was opened on, unchanged: nothing to ask for.
    if (!before && !raced && name === playlist.name) return Promise.resolve();
    const write = async () => {
      await before?.catch(() => undefined);
      if (session !== sessionGeneration) return;
      const given = new AbortController();
      const timer = setTimeout(() => given.abort(), RENAME_TIMEOUT_MS);
      const answer = await renamePlaylist(id, name, given.signal).finally(() =>
        clearTimeout(timer),
      );
      const same = session === sessionGeneration;
      keepEdited(client, playlistQuery(id).queryKey, answer, same);
      const listing = playlistsQuery().queryKey;
      keepEdited(
        client,
        listing,
        client
          .getQueryData(listing)
          ?.map((entry) =>
            entry.id === id ? { ...entry, name: answer.name } : entry,
          ),
        same,
      );
    };
    const run: Promise<void> = write().finally(() => {
      if (renames.get(id) === run) renames.delete(id);
      // Failed too: one given up on may have been written all the same.
      void reload();
    });
    renames.set(id, run);
    return run;
  }

  const items = (
    playlist: MenuPlaylist,
    mine: boolean,
    play?: () => void,
  ): ActionMenuItem[] =>
    playlistMenuItems({
      playlist,
      mine,
      queueLength: player.queue.length,
      t,
      verbs: {
        play,
        addQueue: () =>
          void attempt(async () => {
            await appendToPlaylist(
              playlist.id,
              player.queue.map((song) => song.id),
            );
            await reload();
          }, "playlists.queueError"),
        save: () =>
          void attempt(
            () => downloadPlaylist(playlist.id, playlist.name),
            "playlists.exportError",
          ),
        rename: () => {
          onError(null);
          setRenaming({ playlist, raced: renames.has(playlist.id) });
        },
        publish: (isPublic) =>
          void attempt(async () => {
            await setPlaylistPublic(playlist.id, isPublic);
            await reload();
          }, "playlists.publicError"),
        remove: () =>
          void attempt(async () => {
            await deletePlaylist(playlist.id);
            await onRemoved?.(playlist.id);
            // Its own answer goes, once nothing shows it: held, going back to
            // its page would draw a playlist that no longer exists, with
            // every control. Then the listing alone is read again.
            client.removeQueries({
              queryKey: ["playlists", playlist.id],
              exact: true,
            });
            await client.invalidateQueries({
              queryKey: ["playlists"],
              exact: true,
            });
          }, "playlists.deleteError"),
      },
    });

  return {
    items,
    dialog: renaming ? (
      <RenamePlaylist
        key={renaming.playlist.id}
        name={renaming.playlist.name}
        save={(name) => rename(renaming, name)}
        onLateFailure={() => {
          // One sent since says how it went: this name was given up.
          if (renames.has(renaming.playlist.id)) return;
          onError(t("playlists.renameError"));
        }}
        onClose={() => setRenaming(null)}
      />
    ) : null,
  };
}
