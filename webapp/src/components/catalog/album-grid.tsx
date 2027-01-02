import { Link } from "@tanstack/react-router";

import type { Album } from "../../api";
import { useI18n } from "../../state/i18n";
import { Artwork } from "../artwork/artwork";
import { Icon } from "../layout/icons";
import { useSetMenu } from "../menus/set-menu";
import { type MusicSet, useSetActions } from "./set-actions";
import { ListRoom, useWindowed } from "./windowed";

export function AlbumGrid({ albums }: { albums: Album[] }) {
  const { t } = useI18n();
  const actions = useSetActions();
  const { tileProps, menu } = useSetMenu(actions);
  // A catalogue of thousands draws the rows of cards on screen and not the
  // rest; a short grid — an artist's records, a search answer — is whole.
  const rows = useWindowed<HTMLUListElement>({
    name: "album-grid",
    count: albums.length,
    estimate: 250,
    overscan: 3,
  });

  if (albums.length === 0)
    return <p className="muted">{t("common.noAlbums")}</p>;
  return (
    <>
      <ul className="grid" ref={rows.list} {...rows.focus}>
        {rows.entries.map((entry) => {
          if (entry.kind === "room") {
            return <ListRoom key={entry.key} height={entry.height} />;
          }
          const album = albums[entry.index];
          const set: MusicSet = {
            kind: "album",
            id: album.id,
            title: album.title,
          };
          const held = actions.pending.has(album.id);
          return (
            <li
              key={album.id}
              {...rows.item(entry)}
              {...tileProps(set)}
              // A card left out is still one of the albums: each drawn one says
              // which it is of how many, as the whole list said by being there.
              aria-setsize={rows.windowed ? albums.length : undefined}
              aria-posinset={rows.windowed ? entry.index + 1 : undefined}
            >
              <Link to="/albums/$albumId" params={{ albumId: album.id }}>
                <Artwork artworkId={album.artwork_hash} title={album.title} />
                <strong>{album.title}</strong>
                <span className="muted">
                  {album.artist ?? t("common.variousArtists")}
                  {album.year ? ` · ${album.year}` : ""}
                </span>
              </Link>
              <div className="card-actions">
                <button
                  type="button"
                  className="card-action"
                  disabled={held}
                  aria-label={`${t("card.play")}: ${album.title}`}
                  onClick={() => actions.play(set)}
                >
                  <Icon name="play" size={16} />
                </button>
                <button
                  type="button"
                  className="card-action"
                  disabled={held}
                  aria-label={`${t("card.queue")}: ${album.title}`}
                  onClick={() => actions.enqueue(set)}
                >
                  <Icon name="queue" size={16} />
                </button>
                <button
                  type="button"
                  className="card-action"
                  aria-label={`${t("card.addToPlaylist")}: ${album.title}`}
                  title={t("card.addToPlaylist")}
                  onClick={() => actions.addToPlaylist(set)}
                >
                  <Icon name="addToPlaylist" size={16} />
                </button>
              </div>
            </li>
          );
        })}
      </ul>
      {menu}
    </>
  );
}
