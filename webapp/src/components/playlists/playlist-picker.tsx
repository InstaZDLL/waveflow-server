import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type FormEvent, useEffect, useId, useRef, useState } from "react";

import {
  addMissingToPlaylist,
  createPlaylist,
  currentUser,
  MAX_PLAYLIST_TRACKS,
  type PlaylistSummary,
  playlistCoverArtworkId,
  playlistMembership,
  removeTracksFromPlaylist,
} from "../../api";
import { playlistsQuery } from "../../api/queries";
import { matches, normalizeFilter } from "../../lib/filter";
import {
  type Hold,
  NOT_HELD,
  offered,
  pressOf,
  ticked,
} from "../../lib/playlist-picks";
import { useI18n } from "../../state/i18n";
import { Artwork } from "../artwork/artwork";
import { FilterField } from "../layout/filter-field";
import { Icon } from "../layout/icons";

/** Past this many playlists, a field narrows them by name. */
const FILTERED_FROM = 8;

/** The name the form that makes a playlist is busy under. */
const NEW = "new";

/**
 * Puts tracks in playlists: the window "Add to a playlist…" opens, as the
 * desktop application's does.
 *
 * It **stays open**: a press on a playlist adds at once, and the next press
 * adds to another. Each playlist says by its tick whether it holds the tracks
 * already, and a second press takes back what the first added (`pressOf`).
 * Nothing is added twice: the server appends what the playlist does not hold.
 *
 * Only this account's own playlists: another account's public one is listed
 * beside them elsewhere, but only its owner may change it. A native `<dialog>`
 * opened with `showModal`, as the folder picker is, and drawn with its styles.
 */
export function PlaylistPicker({
  title,
  load,
  onClose,
}: {
  title: string;
  /** The ids of the tracks; read once, as the window opens. */
  load: () => Promise<string[]>;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const client = useQueryClient();
  const dialog = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const nameId = useId();
  const { data, error } = useQuery(playlistsQuery());
  const [tracks, setTracks] = useState<readonly string[] | null>(null);
  const [holds, setHolds] = useState<ReadonlyMap<string, Hold>>(new Map());
  const [unread, setUnread] = useState(false);
  // More than any playlist can take: reading them again would not help.
  const [tooMany, setTooMany] = useState(false);
  // By playlist: one may be written while another is pressed.
  const [busy, setBusy] = useState<ReadonlySet<string>>(new Set());
  const [failed, setFailed] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [filter, setFilter] = useState("");

  // When each was last changed as the window opened: see `offered`.
  const [changedAt, setChangedAt] = useState<Map<string, number> | null>(null);
  if (data && !changedAt) {
    setChangedAt(new Map(data.map((entry) => [entry.id, entry.updated_at])));
  }

  useEffect(() => {
    const node = dialog.current;
    if (node && !node.open) node.showModal();
  }, []);

  useEffect(() => {
    let left = false;
    void (async () => {
      try {
        const ids = [...new Set(await load())];
        if (ids.length > MAX_PLAYLIST_TRACKS) {
          if (!left) setTooMany(true);
          return;
        }
        const held = ids.length ? await playlistMembership(ids) : [];
        if (left) return;
        setHolds(
          new Map(
            held.map((row) => [row.playlist_id, { held: row.held, added: [] }]),
          ),
        );
        setTracks(ids);
      } catch {
        if (!left) setUnread(true);
      }
    })();
    return () => {
      left = true;
    };
  }, [load]);

  const me = currentUser()?.id;
  const own = offered(
    (data ?? []).filter((playlist) => playlist.owner_id === me),
    changedAt ?? new Map(),
  );
  const needle = normalizeFilter(filter);
  const shown = needle
    ? own.filter((playlist) => matches(playlist.name, needle))
    : own;

  /** One write under `key`, its own controls held until it is answered. */
  async function write(key: string, run: () => Promise<void>) {
    setBusy((current) => new Set(current).add(key));
    setFailed(false);
    try {
      await run();
      // How many tracks each holds, its cover, and the page of one open
      // behind this window. Not waited for: the tick has already moved.
      void client.invalidateQueries({ queryKey: ["playlists"] });
    } catch {
      setSaid(null);
      setFailed(true);
    } finally {
      setBusy((current) => {
        const next = new Set(current);
        next.delete(key);
        return next;
      });
    }
  }

  const hold = (id: string, change: (hold: Hold) => Hold) =>
    setHolds((current) =>
      new Map(current).set(id, change(current.get(id) ?? NOT_HELD)),
    );

  function press(playlist: PlaylistSummary) {
    if (!tracks) return;
    if (busy.has(playlist.id)) return;
    const act = pressOf(holds.get(playlist.id) ?? NOT_HELD, tracks);
    if (!act) return;
    void write(playlist.id, async () => {
      if (act.add) {
        const added =
          (await addMissingToPlaylist(playlist.id, tracks)).added ?? [];
        hold(playlist.id, () => ({ held: tracks.length, added }));
        setSaid(
          t("selection.added", { count: added.length, name: playlist.name }),
        );
      } else {
        // One whose file went since stays in the playlist, out of sight: it
        // is not counted as held, and not said to have been removed.
        const { removed } = await removeTracksFromPlaylist(
          playlist.id,
          act.tracks,
        );
        hold(playlist.id, ({ held }) => ({
          held: Math.max(0, held - act.tracks.length),
          added: [],
        }));
        setSaid(
          t("playlistPicker.removed", {
            count: (removed ?? act.tracks).length,
            name: playlist.name,
          }),
        );
      }
    });
  }

  function create(event: FormEvent) {
    event.preventDefault();
    const trimmed = name.trim();
    if (!trimmed || !tracks?.length || busy.has(NEW)) return;
    void write(NEW, async () => {
      const made = await createPlaylist(trimmed, [...tracks]);
      hold(made.id, () => ({ held: tracks.length, added: tracks }));
      setName("");
      setSaid(t("selection.added", { count: tracks.length, name: made.name }));
    });
  }

  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: Escape closes a <dialog> natively
    <dialog
      ref={dialog}
      className="folder-picker playlist-picker"
      aria-labelledby={titleId}
      onClose={onClose}
      onClick={(event) => {
        // A click on the backdrop lands on the dialog itself, outside its box.
        const node = dialog.current;
        if (!node || event.target !== node) return;
        const box = node.getBoundingClientRect();
        const inside =
          event.clientX >= box.left &&
          event.clientX <= box.right &&
          event.clientY >= box.top &&
          event.clientY <= box.bottom;
        if (!inside) node.close();
      }}
    >
      <header>
        <h2 id={titleId}>{title}</h2>
        <button
          type="button"
          className="properties-close"
          aria-label={t("properties.close")}
          onClick={() => dialog.current?.close()}
        >
          <Icon name="close" />
        </button>
      </header>
      <form className="playlist-picker-new" onSubmit={create}>
        <label htmlFor={nameId}>{t("playlistPicker.new")}</label>
        <input
          id={nameId}
          value={name}
          onChange={(event) => setName(event.target.value)}
          maxLength={200}
          placeholder={t("playlistPicker.name")}
        />
        <button
          type="submit"
          className="action-primary"
          aria-disabled={!tracks?.length || busy.has(NEW) || !name.trim()}
        >
          {t("playlistPicker.create")}
        </button>
      </form>
      {own.length > FILTERED_FROM ? (
        <FilterField
          label={t("browse.filterArtists")}
          value={filter}
          onChange={setFilter}
        />
      ) : null}
      {/* A later read that fails leaves the list the first one gave. */}
      {(error && !data) || unread ? (
        <p className="error" role="alert">
          {t(unread ? "playlistPicker.unread" : "playlistPicker.loadError")}
        </p>
      ) : tooMany ? (
        <p className="error" role="alert">
          {t("playlistPicker.tooMany")}
        </p>
      ) : tracks && !tracks.length ? (
        <p className="muted">{t("card.noTracks")}</p>
      ) : data && !own.length ? (
        <p className="muted">{t("playlistPicker.none")}</p>
      ) : needle && !shown.length ? (
        <p className="muted">{t("browse.noMatch")}</p>
      ) : (
        <ul
          className="folder-pick-list"
          aria-label={t("playlistPicker.existing")}
          aria-busy={!tracks}
        >
          {shown.map((playlist) => {
            const held = holds.get(playlist.id) ?? NOT_HELD;
            const total = tracks?.length ?? 0;
            const tick = total ? ticked(held, total) : false;
            return (
              <li key={playlist.id}>
                <button
                  type="button"
                  className="folder-pick"
                  aria-pressed={tick}
                  // Not `disabled`, which drops the keyboard's focus: the
                  // next press is often on this same button.
                  aria-disabled={
                    busy.has(playlist.id) || !tracks || !pressOf(held, tracks)
                  }
                  onClick={() => press(playlist)}
                >
                  <Artwork
                    artworkId={playlistCoverArtworkId(playlist)}
                    title={playlist.name}
                    className="playlist-pick-cover"
                    placeholder={<Icon name="playlists" size={16} />}
                  />
                  <span>{playlist.name}</span>
                  <small className="muted">
                    {t("common.tracks", { count: playlist.song_count })}
                  </small>
                  <small className="playlist-pick-tick" aria-hidden="true">
                    {tick === "mixed"
                      ? `${held.held}/${total}`
                      : tick
                        ? "✓"
                        : null}
                  </small>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      <p className="muted playlist-picker-said" role="status">
        {said}
      </p>
      {failed ? (
        <p className="error" role="alert">
          {t("playlistPicker.failed")}
        </p>
      ) : null}
    </dialog>
  );
}
