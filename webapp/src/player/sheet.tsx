// What is playing, as a sheet over whatever page is open.
import { Link, useLocation } from "@tanstack/react-router";
import {
  type MouseEvent,
  type ReactNode,
  useEffect,
  useLayoutEffect,
  useRef,
} from "react";

import { Artwork } from "../components/artwork/artwork";
import { Icon } from "../components/layout/icons";
import { asideArtwork, asideTransport } from "../lib/aside";
import { useI18n } from "../state/i18n";
import { usePlayer } from "./context";
import {
  AsideScrubber,
  AsideTransport,
  LevelControls,
  QueueScrubber,
  QueueTransport,
} from "./transport";

/**
 * The player opened out: the picture, every control the bar holds — on a
 * phone, where the bar drops the modes and the level, the only place for
 * them — and the ways on to the full page, the words and the queue.
 *
 * It owns no playback. The bar it opened from stays mounted under it and the
 * provider above them both, so opening and closing it touches nothing that
 * sounds.
 *
 * A native `<dialog>` opened with `showModal`, as every sheet here is: the
 * focus trap, Escape, the inert page and the phone's back gesture come from
 * the platform. **Going anywhere closes it**: a link pressed here does so
 * itself, since one to the page already open changes no address, and a change
 * of address does for every other way — a sheet left over the page it was
 * asked to leave for would hide the answer.
 */
export function PlayerSheet({ onClose }: { onClose: () => void }) {
  const { t } = useI18n();
  const player = usePlayer();
  const sheet = useRef<HTMLDialogElement | null>(null);
  const here = useLocation({ select: (location) => location.href });
  const openedAt = useRef(here);
  // Whether the gesture began on the backdrop: a selection started in a title
  // and released outside ends in a click on the dialog itself.
  const pressedOutside = useRef(false);

  useLayoutEffect(() => {
    const node = sheet.current;
    if (node && !node.open) node.showModal();
  }, []);

  useEffect(() => {
    if (here !== openedAt.current) sheet.current?.close();
  }, [here]);

  // The search's own keys, before the search hears them: its field is inert
  // under the sheet, and focus sent there goes nowhere.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key.toLowerCase() === "k" && (event.ctrlKey || event.metaKey))
        sheet.current?.close();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  /** For a link: closes on a press that leaves, not on one for a new tab. */
  const leave = (event: MouseEvent) => {
    if (
      event.button === 0 &&
      !event.metaKey &&
      !event.ctrlKey &&
      !event.shiftKey &&
      !event.altKey
    ) {
      sheet.current?.close();
    }
  };

  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: dismissing by keyboard is Escape, which <dialog> handles natively
    <dialog
      ref={sheet}
      className="player-sheet"
      aria-label={t("nav.playing")}
      onClose={onClose}
      onMouseDown={(event) => {
        pressedOutside.current = event.target === sheet.current;
      }}
      onClick={(event) => {
        if (pressedOutside.current && event.target === sheet.current)
          sheet.current?.close();
      }}
    >
      <div className="player-sheet-body">
        <header>
          <span className="eyebrow">{t("nav.playing")}</span>
          <button
            type="button"
            aria-label={t("player.collapse")}
            onClick={() => sheet.current?.close()}
          >
            <Icon name="chevronDown" />
          </button>
        </header>
        {player.aside ? (
          <AsideSheet leave={leave} />
        ) : (
          <QueueSheet leave={leave} />
        )}
      </div>
    </dialog>
  );
}

type SheetProps = { leave: (event: MouseEvent) => void };

/** The level and the ways out, which every sheet ends with. */
function SheetFoot({
  leave,
  children,
}: SheetProps & {
  /** The ways on that belong to what is playing, before the queue's. */
  children: ReactNode;
}) {
  const { t } = useI18n();
  return (
    <>
      <div className="player-sheet-level">
        <LevelControls />
      </div>
      <nav className="player-sheet-links" aria-label={t("player.elsewhere")}>
        {children}
        <Link to="/queue" onClick={leave}>
          <Icon name="queue" size={18} />
          {t("nav.queue")}
        </Link>
      </nav>
    </>
  );
}

function QueueSheet({ leave }: SheetProps) {
  const { t } = useI18n();
  const player = usePlayer();
  const song = player.current;
  if (!song) return null;
  const artist = song.artist ?? t("common.unknownArtist");
  return (
    <>
      <Artwork
        artworkId={song.artwork_hash}
        title={song.title}
        className="player-sheet-cover"
      />
      <div className="player-sheet-names">
        <h2>
          {song.album_id ? (
            <Link
              to="/albums/$albumId"
              params={{ albumId: song.album_id }}
              onClick={leave}
            >
              {song.title}
            </Link>
          ) : (
            song.title
          )}
        </h2>
        <p>
          {song.artist_id ? (
            <Link
              to="/artists/$artistId"
              params={{ artistId: song.artist_id }}
              onClick={leave}
            >
              {artist}
            </Link>
          ) : (
            artist
          )}
        </p>
        {player.error ? (
          <p className="error" role="alert">
            {t("player.error")}
          </p>
        ) : null}
      </div>
      <QueueScrubber />
      <QueueTransport />
      <SheetFoot leave={leave}>
        <Link to="/playing" onClick={leave}>
          <Icon name="expand" size={18} />
          {t("player.fullPage")}
        </Link>
        <Link to="/playing" search={{ view: "lyrics" }} onClick={leave}>
          <Icon name="lyrics" size={18} />
          {t("playing.viewLyrics")}
        </Link>
      </SheetFoot>
    </>
  );
}

function AsideSheet({ leave }: SheetProps) {
  const { t } = useI18n();
  const player = usePlayer();
  const aside = player.aside;
  if (!aside) return null;
  const live = aside.kind === "live";
  const title = live ? aside.station.name : aside.episode.title;
  return (
    <>
      <Artwork
        artworkId={asideArtwork(aside)}
        title={title}
        className="player-sheet-cover"
        placeholder={<Icon name={live ? "radio" : "podcasts"} size={72} />}
      />
      <div className="player-sheet-names">
        <h2>{title}</h2>
        {live ? (
          <p>
            <span className="badge live-badge">{t("player.live")}</span>
          </p>
        ) : (
          <p>{aside.episode.channel_title}</p>
        )}
        {player.asideError ? (
          <p className="error" role="alert">
            {live ? t("player.liveError") : t("podcasts.playbackError")}
          </p>
        ) : null}
      </div>
      {asideTransport(aside.kind).progress ? <AsideScrubber /> : null}
      <AsideTransport aside={aside} />
      <SheetFoot leave={leave}>
        {live ? (
          <Link to="/radio" onClick={leave}>
            <Icon name="radio" size={18} />
            {t("nav.radio")}
          </Link>
        ) : (
          <Link
            to="/podcasts"
            search={{ channel: aside.episode.channel_id }}
            onClick={leave}
          >
            <Icon name="podcasts" size={18} />
            {t("nav.podcasts")}
          </Link>
        )}
      </SheetFoot>
    </>
  );
}
