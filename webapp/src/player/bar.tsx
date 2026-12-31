// The bar at the foot of the shell: the queue's transport, or the aside's.
import { Link } from "@tanstack/react-router";
import { type Ref, useRef, useState } from "react";

import { Artwork } from "../components/artwork/artwork";
import { Icon } from "../components/layout/icons";
import { type Aside, asideArtwork, asideTransport } from "../lib/aside";
import { useI18n } from "../state/i18n";
import { usePlayer } from "./context";
import { PlayerSheet } from "./sheet";
import {
  AsideScrubber,
  AsideTransport,
  LevelControls,
  QueueScrubber,
  QueueTransport,
} from "./transport";

/** The level and the way to the queue, at the bar's far end. */
function BarAside() {
  const { t } = useI18n();
  return (
    <div className="player-aside">
      <LevelControls />
      <Link className="nav-action" to="/queue">
        <Icon name="queue" size={18} />
        <span>{t("nav.queue")}</span>
      </Link>
    </div>
  );
}

type OpenerProps = { onOpen: () => void; opener: Ref<HTMLButtonElement> };

/**
 * Opens the sheet, and lies over the names rather than around them: an error
 * is announced from among them, and an alert inside a button is not one.
 */
function OpenSheet({ onOpen, opener }: OpenerProps) {
  const { t } = useI18n();
  return (
    <button
      ref={opener}
      type="button"
      className="player-open"
      aria-label={t("player.expand")}
      aria-haspopup="dialog"
      onClick={onOpen}
    >
      <Icon name="chevronUp" size={18} />
    </button>
  );
}

/**
 * The bar while a station or an episode plays aside from the queue.
 *
 * A station is live: a badge says so, and there is nothing to seek in and no
 * next to go to. An episode has its position and a scrubber, and no next
 * either, because an episode that ends stops. Shuffle and repeat are the
 * queue's and are not offered.
 */
function AsideBar({ aside, ...opening }: OpenerProps & { aside: Aside }) {
  const player = usePlayer();
  const { t } = useI18n();
  const live = aside.kind === "live";
  const transport = asideTransport(aside.kind);
  return (
    <footer className="player player-with-aside" data-aside={aside.kind}>
      {/* The station's image or the channel's cover, which the server
          fetched into the artwork store; the generic symbol until it comes,
          and for good when there is none. */}
      <Artwork
        artworkId={asideArtwork(aside)}
        title={live ? aside.station.name : aside.episode.title}
        className="player-cover"
        placeholder={<Icon name={live ? "radio" : "podcasts"} size={26} />}
      />
      <div className="player-track">
        <strong>{live ? aside.station.name : aside.episode.title}</strong>
        {live ? (
          <span className="badge live-badge">{t("player.live")}</span>
        ) : (
          <span>{aside.episode.channel_title}</span>
        )}
        {player.asideError ? (
          <small role="alert">
            {live ? t("player.liveError") : t("podcasts.playbackError")}
          </small>
        ) : null}
        <OpenSheet {...opening} />
      </div>
      <AsideTransport aside={aside} />
      {transport.progress ? <AsideScrubber /> : null}
      <BarAside />
    </footer>
  );
}

/** The bar for the queue's current track. */
function QueueBar(opening: OpenerProps) {
  const player = usePlayer();
  const { t } = useI18n();
  if (!player.current) return null;
  const cover = (
    <Artwork
      artworkId={player.current.artwork_hash}
      title={player.current.title}
      className="player-cover"
    />
  );
  return (
    <footer className="player">
      {/* The cover is the way back to what is playing. Without it the only
          route to the album of the current track is to remember its name and
          search for it. */}
      {player.current.album_id ? (
        <Link
          to="/albums/$albumId"
          params={{ albumId: player.current.album_id }}
          aria-label={`${t("player.openAlbum")}: ${player.current.album ?? player.current.title}`}
        >
          {cover}
        </Link>
      ) : (
        cover
      )}
      <div className="player-track">
        <strong>{player.current.title}</strong>
        <span>{player.current.artist ?? t("common.unknownArtist")}</span>
        {player.error ? <small role="alert">{t("player.error")}</small> : null}
        <OpenSheet {...opening} />
      </div>
      <QueueTransport />
      <QueueScrubber />
      <BarAside />
    </footer>
  );
}

/**
 * Render the persistent controls for the currently selected track, and the
 * sheet its names open.
 */
export function PlayerBar() {
  const player = usePlayer();
  const [open, setOpen] = useState(false);
  const opener = useRef<HTMLButtonElement | null>(null);
  const something = Boolean(player.aside ?? player.current);
  // Adjusted while rendering: a player with nothing left in it takes its
  // sheet away, and the next track played must not bring it back unasked.
  if (open && !something) setOpen(false);
  if (!something) return null;
  const show = () => setOpen(true);
  // The dialog hands focus back to the button that opened it. A station
  // closed from the sheet took that button away with its bar, and the queue's
  // is the one in its place.
  const closed = () => {
    setOpen(false);
    if (document.activeElement === document.body) opener.current?.focus();
  };
  return (
    <>
      {player.aside ? (
        <AsideBar aside={player.aside} onOpen={show} opener={opener} />
      ) : (
        <QueueBar onOpen={show} opener={opener} />
      )}
      {open ? <PlayerSheet onClose={closed} /> : null}
    </>
  );
}
