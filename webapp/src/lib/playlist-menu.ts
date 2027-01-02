import type { ActionMenuItem } from "../components/menus/action-menu";
import type { TranslationKey } from "../state/i18n";

/** What a playlist's menu needs to know of it, listed or opened. */
export type MenuPlaylist = {
  id: string;
  name: string;
  public: boolean;
  /** Entries this account can play. */
  songCount: number;
};

/** What each entry of the menu does, once the menu has decided to show it. */
export type PlaylistVerbs = {
  /** Left out where the screen has a Play of its own beside the menu. */
  play?: () => void;
  addQueue: () => void;
  save: () => void;
  rename: () => void;
  publish: (isPublic: boolean) => void;
  remove: () => void;
};

type Translate = (key: TranslationKey) => string;

/**
 * The entries of one playlist's menu, for the account looking at it.
 *
 * Every action the list of playlists used to lay out as a row of buttons, in
 * the order it had them. An action that could not be taken was a disabled
 * button there and is no entry here: a menu has no use for an entry that does
 * nothing. Only the owner may change a playlist — the server answers anyone
 * else's edit 404 — so another account's public playlist offers what reads it.
 */
export function playlistMenuItems({
  playlist,
  mine,
  queueLength,
  verbs,
  t,
}: {
  playlist: MenuPlaylist;
  mine: boolean;
  /** How many tracks the player's queue holds, which "Add queue" appends. */
  queueLength: number;
  verbs: PlaylistVerbs;
  t: Translate;
}): ActionMenuItem[] {
  const items: ActionMenuItem[] = [];
  const play = verbs.play;
  if (play && playlist.songCount > 0) {
    items.push({ key: "play", label: t("playlists.play"), run: play });
  }
  if (mine && queueLength > 0) {
    items.push({
      key: "add-queue",
      label: t("playlists.addQueue"),
      run: verbs.addQueue,
    });
  }
  if (playlist.songCount > 0) {
    items.push({ key: "save", label: t("playlists.export"), run: verbs.save });
  }
  if (mine) {
    items.push(
      { key: "rename", label: t("filed.rename"), run: verbs.rename },
      {
        key: "public",
        label: t("playlists.public"),
        checked: playlist.public,
        run: () => verbs.publish(!playlist.public),
      },
      {
        key: "delete",
        label: t("common.delete"),
        danger: true,
        run: verbs.remove,
      },
    );
  }
  return items;
}
