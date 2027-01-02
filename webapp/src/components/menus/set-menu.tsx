import { type MouseEvent, useState } from "react";
import { createPortal } from "react-dom";

import { useI18n } from "../../state/i18n";
import type { MusicSet, SetActions } from "../catalog/set-actions";
import { PopupMenu } from "./popup-menu";

/**
 * The right click on an album's or an artist's tile: what its buttons do, in
 * words, where a right click looks for it.
 *
 * A mouse's way, and the keyboard's own menu key's. Not a finger's: a long
 * press on a link is the browser's, to open it in a tab, and a touch screen
 * shows the tile's buttons all the time.
 */
export function useSetMenu(actions: SetActions) {
  const { t } = useI18n();
  const [opened, setOpened] = useState<{
    set: MusicSet;
    x: number;
    y: number;
    returnTo: HTMLElement | null;
  } | null>(null);

  const tileProps = (set: MusicSet) => ({
    onContextMenu: (event: MouseEvent<HTMLElement>) => {
      const native = event.nativeEvent as globalThis.MouseEvent & {
        pointerType?: string;
      };
      if (native.pointerType === "touch") return;
      event.preventDefault();
      // Raised by a key it carries no position, and opens under the tile.
      const rect = event.currentTarget.getBoundingClientRect();
      const keyed = event.clientX === 0 && event.clientY === 0;
      setOpened({
        set,
        x: keyed ? rect.left + 24 : event.clientX,
        y: keyed ? rect.bottom : event.clientY,
        returnTo: event.currentTarget.querySelector("a"),
      });
    },
  });

  const menu = opened
    ? createPortal(
        <PopupMenu
          label={t("trackMenu.label", { title: opened.set.title })}
          x={opened.x}
          y={opened.y}
          items={[
            {
              key: "play",
              icon: "play",
              label: t("card.play"),
              run: () => actions.play(opened.set),
            },
            {
              key: "queue",
              icon: "queue",
              label: t("card.queue"),
              run: () => actions.enqueue(opened.set),
            },
            {
              key: "playlist",
              icon: "addToPlaylist",
              label: t("selection.playlist"),
              opensDialog: true,
              run: () => {
                setOpened(null);
                actions.addToPlaylist(opened.set, opened.returnTo);
              },
            },
          ]}
          onClose={(refocus) => {
            setOpened(null);
            if (refocus) opened.returnTo?.focus();
          }}
        />,
        document.body,
      )
    : null;

  return { tileProps, menu };
}
