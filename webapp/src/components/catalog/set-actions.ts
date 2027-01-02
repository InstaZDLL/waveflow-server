import { useRef, useState } from "react";

import { getAlbum, listArtistSongs, type Song } from "../../api";
import { usePlayer } from "../../player/player";
import { type TranslationKey, useI18n } from "../../state/i18n";
import { useAddToPlaylist } from "../playlists/add-to-playlist";

/** An album or an artist: what is played, queued or kept as one. */
export type MusicSet = { kind: "album" | "artist"; id: string; title: string };

const songsOf = async (set: MusicSet): Promise<Song[]> =>
  set.kind === "album"
    ? (await getAlbum(set.id)).songs
    : await listArtistSongs(set.id);

/**
 * Playing an album or an artist from its tile, queueing it, or putting it in a
 * playlist. A tile holds a name and a cover, not the tracks, so each of these
 * reads them first; a failed read leaves the queue alone rather than
 * half-filling it.
 */
export function useSetActions() {
  const player = usePlayer();
  const { t } = useI18n();
  const addToPlaylist = useAddToPlaylist();
  // A set and not one id: two albums can be in flight at once, and a single
  // slot let whichever answered first clear the other one's guard. The second
  // album's buttons came back to life while its own request was still out, so
  // a second press on "add to queue" queued the album twice.
  const [pending, setPending] = useState<ReadonlySet<string>>(new Set());
  // The reads under way. A right click's menu has no button to hold, so what
  // it asks of a set being read waits for that same read: "Play" then "Add to
  // queue" do both, in that order.
  const reading = useRef(
    new Map<string, { songs: Promise<Song[]>; waiting: number }>(),
  );
  // Those to be queued: asking twice before the first is done is asking once.
  const queueing = useRef(new Set<string>());
  const [notice, setNotice] = useState<TranslationKey | null>(null);

  async function withSongs(set: MusicSet, use: (songs: Song[]) => void) {
    const read = reading.current.get(set.id) ?? {
      songs: songsOf(set),
      waiting: 0,
    };
    read.waiting += 1;
    reading.current.set(set.id, read);
    setNotice(null);
    setPending((current) => new Set(current).add(set.id));
    try {
      const songs = await read.songs;
      if (songs.length) use(songs);
      // An artist credited as a composer only is listed, and has none.
      else setNotice("card.noTracks");
    } catch {
      setNotice("card.readError");
    } finally {
      read.waiting -= 1;
      if (!read.waiting) {
        reading.current.delete(set.id);
        setPending((current) => {
          const next = new Set(current);
          next.delete(set.id);
          return next;
        });
      }
    }
  }

  return {
    /** The sets whose tracks are being read: their buttons are held. */
    pending,
    /** Why the last of these did nothing, for the page to say. */
    notice,
    play: (set: MusicSet) => {
      // Inside the click, before the tracks are read (see `prime`).
      player.prime();
      const wanted = player.claim();
      void withSongs(set, (songs) => {
        if (wanted()) player.play(songs, 0);
      });
    },
    enqueue: (set: MusicSet) => {
      if (queueing.current.has(set.id)) return;
      queueing.current.add(set.id);
      void withSongs(set, player.enqueue).finally(() =>
        queueing.current.delete(set.id),
      );
    },
    addToPlaylist: (set: MusicSet, returnTo?: HTMLElement | null) =>
      addToPlaylist({
        title: t("playlistPicker.title", { name: set.title }),
        load: async () => (await songsOf(set)).map((song) => song.id),
        returnTo,
      }),
  };
}

export type SetActions = ReturnType<typeof useSetActions>;
