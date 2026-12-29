// The account's playlists in the rail: a handful, then the way to the rest.
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useId, useState } from "react";

import { currentUser, playlistCoverArtworkId } from "../api";
import { playlistsQuery } from "../api/queries";
import { Artwork } from "../components/artwork/artwork";
import { Icon } from "../components/layout/icons";
import { useI18n } from "../state/i18n";

/**
 * How many playlists the rail names before it points at the page that lists
 * them all. An account with a hundred and fifty must not get back, in the
 * rail, the crowding the rail was thinned to remove.
 */
export const RAIL_PLAYLISTS = 8;

const FOLDED_KEY = "waveflow.rail.playlists";

function readFolded(): boolean {
  try {
    return localStorage.getItem(FOLDED_KEY) === "folded";
  } catch {
    return false;
  }
}

/**
 * The account's own playlists, the ones changed last first.
 *
 * Its own only: the listing also answers the playlists other accounts made
 * public, which are somewhere to visit and not somewhere this account keeps
 * things. By last change rather than by name, because among many the eight
 * worth a shortcut are the ones being worked on, not the first of the
 * alphabet.
 *
 * Nothing is drawn until the listing answers with at least one: a heading
 * over an empty list is a control that does nothing. The section folds, and
 * remembers it in this browser.
 */
export function RailPlaylists() {
  const { t } = useI18n();
  const user = currentUser();
  const { data } = useQuery(playlistsQuery());
  const [folded, setFolded] = useState(readFolded);
  const listId = useId();
  const own = (data ?? [])
    .filter((playlist) => playlist.owner_id === user?.id)
    .sort((a, b) => b.updated_at - a.updated_at);
  if (own.length === 0) return null;

  function toggle() {
    const next = !folded;
    setFolded(next);
    try {
      localStorage.setItem(FOLDED_KEY, next ? "folded" : "open");
    } catch {
      // The section still folds for this visit without persistence.
    }
  }

  return (
    <div className="rail-playlists">
      <button
        type="button"
        className="rail-playlists-toggle"
        aria-expanded={!folded}
        aria-controls={listId}
        onClick={toggle}
      >
        <span>{t("nav.myPlaylists")}</span>
        <Icon name="chevronDown" size={14} />
      </button>
      <ul id={listId} hidden={folded}>
        {own.slice(0, RAIL_PLAYLISTS).map((playlist) => (
          <li key={playlist.id}>
            <Link
              to="/playlists/$playlistId"
              params={{ playlistId: playlist.id }}
            >
              <Artwork
                artworkId={playlistCoverArtworkId(playlist)}
                title=""
                className="rail-playlist-cover"
                placeholder={<Icon name="playlists" size={16} />}
              />
              <span>{playlist.name}</span>
            </Link>
          </li>
        ))}
        {own.length > RAIL_PLAYLISTS ? (
          <li>
            <Link to="/playlists" className="rail-playlists-all">
              <span>{t("nav.allPlaylists")}</span>
            </Link>
          </li>
        ) : null}
      </ul>
    </div>
  );
}
