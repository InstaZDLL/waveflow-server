import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";

import { useI18n } from "../../state/i18n";
import { Artwork } from "../artwork/artwork";
import { Icon, type IconName } from "../layout/icons";
import { ActionMenu, type ActionMenuItem } from "../menus/action-menu";

/**
 * One playlist in the grid: its cover, its name under it, and what it holds.
 *
 * The tile is the way onto the playlist's own page where it has one. A smart
 * playlist has none — it is rules, evaluated when it is played — so its tile
 * plays it instead, and says so to a screen reader before its name.
 *
 * Everything else a playlist offers sits on the cover, as an album's buttons
 * do: a Play for the tile that is a link, and a "⋯" for the rest. They are
 * beside the link and not inside it — a button nested in an anchor is neither
 * valid nor reachable by keyboard.
 */
export function PlaylistTile({
  name,
  detail,
  coverId,
  icon = "playlists",
  badge,
  playlistId,
  onPlay,
  playDisabled = false,
  menu,
  menuDisabled = false,
  className,
}: {
  name: string;
  /** The line under the name: how many tracks, how long, whose. */
  detail: string;
  /** What `Artwork` draws, or `null` for the icon alone. */
  coverId: string | null;
  /** The symbol an empty cover shows. */
  icon?: IconName;
  /** A marker on the cover, in words or with words for a screen reader. */
  badge?: ReactNode;
  /** The playlist's page, for a playlist that has one. */
  playlistId?: string;
  onPlay: () => void;
  playDisabled?: boolean;
  menu: ActionMenuItem[];
  /** Held while one of the menu's actions is under way. */
  menuDisabled?: boolean;
  className?: string;
}) {
  const { t } = useI18n();
  const body = (
    <>
      <span className="mix-cover">
        <Artwork
          artworkId={coverId}
          title={name}
          placeholder={<Icon name={icon} size={44} />}
        />
        {badge ? <span className="mix-badge">{badge}</span> : null}
      </span>
      <strong>{name}</strong>
      <span className="muted">{detail}</span>
    </>
  );
  return (
    <li className={className ? `playlist-tile ${className}` : "playlist-tile"}>
      {playlistId ? (
        <Link
          className="playlist-tile-main"
          to="/playlists/$playlistId"
          params={{ playlistId }}
        >
          {body}
        </Link>
      ) : (
        <button
          type="button"
          className="link playlist-tile-main"
          onClick={onPlay}
          disabled={playDisabled}
        >
          <span className="visually-hidden">{t("card.play")}: </span>
          {body}
        </button>
      )}
      <div className="card-actions">
        {playlistId ? (
          <button
            type="button"
            className="card-action"
            disabled={playDisabled}
            aria-label={`${t("card.play")}: ${name}`}
            onClick={onPlay}
          >
            <Icon name="play" size={16} />
          </button>
        ) : null}
        {menu.length ? (
          <ActionMenu
            label={t("playlists.actions", { name })}
            items={menu}
            disabled={menuDisabled}
            // One of the cover's buttons, and drawn as the Play beside it.
            className="card-action"
          />
        ) : null}
      </div>
    </li>
  );
}
