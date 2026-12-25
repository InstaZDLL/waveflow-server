import { useQueryClient } from "@tanstack/react-query";

import { appendToPlaylist, deletePlaylist, setPlaylistPublic } from "../../api";
import { type MenuPlaylist, playlistMenuItems } from "../../lib/playlist-menu";
import { usePlayer } from "../../player/player";
import { type TranslationKey, useI18n } from "../../state/i18n";
import type { ActionMenuItem } from "../menus/action-menu";
import { downloadPlaylist } from "./playlist-import";

/**
 * The menu's entries wired to the server, for the two screens that show one:
 * the list of playlists and a playlist's own page.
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
}) {
  const { t } = useI18n();
  const player = usePlayer();
  const client = useQueryClient();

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

  return (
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
}
