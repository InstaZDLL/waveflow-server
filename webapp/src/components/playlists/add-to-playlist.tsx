import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useState,
} from "react";

import { PlaylistPicker } from "./playlist-picker";

/** What is to be put in a playlist, and how its tracks are read. */
export type Addition = {
  /** The window's title, which names what is being added. */
  title: string;
  /** The ids of the tracks, in the order they are to be added. */
  load: () => Promise<string[]>;
  /**
   * Where focus goes once the window closes: what opened the menu that opened
   * it. Left out, the browser gives it back to what had it.
   */
  returnTo?: HTMLElement | null;
};

const AddToPlaylistContext = createContext<(addition: Addition) => void>(
  () => undefined,
);

/**
 * One "add to a playlist" window for the whole shell: a track's menu, an
 * album, an artist and a selection all open the same one.
 */
export function AddToPlaylistProvider({ children }: { children: ReactNode }) {
  const [addition, setAddition] = useState<Addition | null>(null);
  const open = useCallback((next: Addition) => setAddition(next), []);
  return (
    <AddToPlaylistContext.Provider value={open}>
      {children}
      {addition ? (
        <PlaylistPicker
          title={addition.title}
          load={addition.load}
          onClose={() => {
            setAddition(null);
            const { returnTo } = addition;
            if (returnTo === undefined) return;
            // The row it was opened from may have left the page: its track
            // was taken out of the playlist shown there.
            if (returnTo?.isConnected) returnTo.focus();
            else document.getElementById("main-content")?.focus();
          }}
        />
      ) : null}
    </AddToPlaylistContext.Provider>
  );
}

/** Opens the window for a set of tracks. */
export const useAddToPlaylist = () => useContext(AddToPlaylistContext);
