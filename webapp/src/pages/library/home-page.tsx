// The home page: what to play now, drawn from what the server already answers.
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { type ReactNode, useState } from "react";

import {
  currentUser,
  getMix,
  getPlaylist,
  playlistCoverArtworkId,
  type Song,
} from "../../api";
import {
  historyTracksQuery,
  mixesQuery,
  newestAlbumsQuery,
  playlistsQuery,
} from "../../api/queries";
import { Artwork } from "../../components/artwork/artwork";
import { AlbumGrid } from "../../components/catalog/album-grid";
import { MixCover } from "../../components/catalog/mix-shelves";
import { SongTable } from "../../components/catalog/song-table";
import { Icon } from "../../components/layout/icons";
import {
  EmptyState,
  Loading,
  PageHeader,
} from "../../components/layout/page-shell";
import { mixTitle } from "../../lib/mixes";
import { usePlayer } from "../../player/player";
import { useI18n } from "../../state/i18n";
import { useScopeId } from "../../state/library-scope";
import { useLocalDay } from "../../state/local-day";

/**
 * How many of each thing the home page shows. A glance, not a listing: each
 * shelf ends in the way to the page that has the rest.
 *
 * The tracks are the dearest. `GET /history` answers plays, not songs, and
 * each distinct track costs a request — which is why the history page stops
 * at fifty and this page far sooner.
 */
const HOME_TRACKS = 5;
const HOME_ALBUMS = 6;
const HOME_PLAYLISTS = 6;

/** What the banner puts forward: a mix of the day, or failing that a playlist. */
type Featured = {
  key: string;
  kicker: string;
  title: string;
  tracks: number;
  cover: ReactNode;
  /** The title, as the link to the page it opens. */
  link: ReactNode;
  songs: () => Promise<Song[]>;
};

/** A shelf of the page: its title, the way to the rest, and what it holds. */
function Shelf({
  title,
  more,
  children,
}: {
  title: string;
  /** The link to the page that lists everything, drawn at the title's end. */
  more: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="home-shelf">
      <header>
        <h3>{title}</h3>
        {more}
      </header>
      {children}
    </section>
  );
}

/**
 * The banner: one thing to press play on.
 *
 * A mix the server drew for this account today, or failing that the
 * account's playlist changed last. Not "the playlist last listened to": a
 * play is recorded as a track and a time, with nothing saying where it was
 * started from.
 */
function Banner({ featured }: { featured: Featured }) {
  const { t } = useI18n();
  const player = usePlayer();
  const [pending, setPending] = useState(false);
  const [failed, setFailed] = useState(false);

  async function play() {
    // Inside the click, before anything is read (see `prime`).
    player.prime();
    setPending(true);
    setFailed(false);
    try {
      const songs = await featured.songs();
      if (songs.length) player.play(songs, 0);
      // Nothing this account can play in it: said, since a button that does
      // nothing when pressed reads as a button that is broken.
      else setFailed(true);
    } catch {
      setFailed(true);
    } finally {
      setPending(false);
    }
  }

  return (
    <header className="home-banner">
      <div className="home-banner-text">
        <span className="page-kicker">{featured.kicker}</span>
        <h2>{featured.link}</h2>
        <p className="muted">
          {t("common.tracks", { count: featured.tracks })}
        </p>
        <div className="home-banner-actions">
          <button
            type="button"
            className="action-primary"
            disabled={pending}
            onClick={() => void play()}
          >
            <Icon name="play" size={18} />
            {t("card.play")}
          </button>
        </div>
        {failed ? (
          <p className="error" role="alert">
            {t("mixes.failed", { title: featured.title })}
          </p>
        ) : null}
      </div>
      <div className="home-banner-cover">{featured.cover}</div>
    </header>
  );
}

/**
 * Render the home page for the active library.
 *
 * Every shelf is a question the client already asked somewhere else, so the
 * page adds no route to the server: the day's mixes, the plays, the albums
 * newest first, the account's playlists. A shelf with nothing to show is not
 * drawn, and neither is one whose question failed: each has a page of its
 * own that says why.
 */
export function HomePage() {
  const { t } = useI18n();
  const scope = useScopeId();
  const user = currentUser();
  const day = useLocalDay();
  const mixes = useQuery(mixesQuery(scope, day));
  const played = useQuery(historyTracksQuery(HOME_TRACKS));
  const albums = useQuery(newestAlbumsQuery(scope, HOME_ALBUMS));
  const playlists = useQuery(playlistsQuery());

  const own = (playlists.data ?? [])
    .filter((playlist) => playlist.owner_id === user?.id)
    .sort((a, b) => b.updated_at - a.updated_at);
  const mix = mixes.data?.[0];
  // Only once the mixes have answered: put forward while they were still on
  // their way, the playlist would be swapped for a mix under the pointer.
  const latest = mixes.isPending
    ? undefined
    : own.find((playlist) => playlist.song_count > 0);
  const featured: Featured | null = mix
    ? {
        key: `mix ${mix.id}`,
        kicker: t("home.mixOfTheDay"),
        title: mixTitle(mix, t),
        tracks: mix.track_count,
        cover: (
          <MixCover hashes={mix.artwork_hashes} title={mixTitle(mix, t)} />
        ),
        link: (
          <Link to="/mixes/$mixId" params={{ mixId: mix.id }}>
            {mixTitle(mix, t)}
          </Link>
        ),
        songs: async () => (await getMix(mix.id, scope)).songs,
      }
    : latest
      ? {
          key: `playlist ${latest.id}`,
          kicker: t("home.fromPlaylists"),
          title: latest.name,
          tracks: latest.song_count,
          cover: (
            <Artwork
              artworkId={playlistCoverArtworkId(latest)}
              title={latest.name}
            />
          ),
          link: (
            <Link
              to="/playlists/$playlistId"
              params={{ playlistId: latest.id }}
            >
              {latest.name}
            </Link>
          ),
          songs: async () => (await getPlaylist(latest.id)).songs,
        }
      : null;

  const tracks = played.data ?? [];
  const newest = (albums.data ?? []).slice(0, HOME_ALBUMS);
  const questions = [mixes, played, albums, playlists];
  const nothing =
    !featured && tracks.length === 0 && newest.length === 0 && own.length === 0;
  // Empty is every question answered with nothing. One that failed is not an
  // answer: with nothing else to draw, the page says it could not be read
  // rather than that there is no music.
  const empty = nothing && questions.every((query) => query.isSuccess);
  const failure = nothing
    ? questions.find((query) => query.isError)?.error
    : undefined;
  // Nothing drawn yet and something still on its way: said as a wait, so a
  // slow server does not look like a page with nothing on it.
  const waiting =
    nothing && !failure && questions.some((query) => query.isPending);

  return (
    <section className="home" aria-label={t("nav.homePage")}>
      {featured ? (
        <Banner key={featured.key} featured={featured} />
      ) : (
        <PageHeader title={t("nav.homePage")} />
      )}
      {empty ? <EmptyState message={t("home.empty")} /> : null}
      {failure ? <Loading error={failure} /> : null}
      {waiting ? <Loading error={null} /> : null}
      {tracks.length > 0 ? (
        <Shelf
          title={t("nav.history")}
          more={<Link to="/history">{t("home.seeAll")}</Link>}
        >
          <SongTable songs={tracks} />
        </Shelf>
      ) : null}
      {newest.length > 0 ? (
        <Shelf
          title={t("home.newAlbums")}
          more={<Link to="/albums">{t("home.seeAll")}</Link>}
        >
          <AlbumGrid albums={newest} />
        </Shelf>
      ) : null}
      {own.length > 0 ? (
        <Shelf
          title={t("nav.myPlaylists")}
          more={<Link to="/playlists">{t("home.seeAll")}</Link>}
        >
          <ul className="home-cards">
            {own.slice(0, HOME_PLAYLISTS).map((playlist) => (
              <li key={playlist.id}>
                <Link
                  to="/playlists/$playlistId"
                  params={{ playlistId: playlist.id }}
                >
                  <Artwork
                    artworkId={playlistCoverArtworkId(playlist)}
                    title={playlist.name}
                  />
                  <strong>{playlist.name}</strong>
                  <span className="muted">
                    {t("common.tracks", { count: playlist.song_count })}
                  </span>
                </Link>
              </li>
            ))}
          </ul>
        </Shelf>
      ) : null}
    </section>
  );
}
