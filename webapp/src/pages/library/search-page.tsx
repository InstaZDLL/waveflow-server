import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";

import type { AcquisitionResult, Album, Song } from "../../api";
import {
  acquisitionSearchQuery,
  capabilitiesQuery,
  searchQuery,
} from "../../api/queries";
import { AcquisitionResults } from "../../components/catalog/acquisition-results";
import { AlbumGrid } from "../../components/catalog/album-grid";
import { SongTable } from "../../components/catalog/song-table";
import { Loading, PageHeader } from "../../components/layout/page-shell";
import { useI18n } from "../../state/i18n";
import { useLibraryScope } from "../../state/library-scope";

/**
 * How long the typing has to settle before the search is asked.
 *
 * A quarter of a second: long enough that a word typed at speed asks once,
 * short enough that the answer feels like a consequence of the typing rather
 * than of stopping. The submit button stays for keyboard submission, and it
 * does not wait.
 */
const SEARCH_DEBOUNCE_MS = 250;

/** Case, accents and punctuation do not make two album titles different. */
function normalize(value: string | null | undefined): string {
  return (value ?? "")
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
}

/**
 * Whether a MusicBrainz release is already one of the library's albums or the
 * album a found track belongs to. The names come from tags and from
 * MusicBrainz, so punctuation and credit order differ; the normalized title
 * has to match and one artist credit has to contain the other.
 */
export function sameRelease(
  title: string | null | undefined,
  artist: string | null | undefined,
  result: AcquisitionResult,
): boolean {
  const localTitle = normalize(title);
  const localArtist = normalize(artist);
  const wantedTitle = normalize(result.title);
  const wantedArtist = normalize(result.artist);
  if (!localTitle || !localArtist || !wantedTitle || !wantedArtist) {
    return false;
  }
  if (localTitle !== wantedTitle) return false;
  return (
    localArtist === wantedArtist ||
    localArtist.includes(wantedArtist) ||
    wantedArtist.includes(localArtist)
  );
}

function alreadyInLibrary(
  result: AcquisitionResult,
  albums: Album[],
  songs: Song[],
): boolean {
  return (
    albums.some((album) => sameRelease(album.title, album.artist, result)) ||
    songs.some((song) => sameRelease(song.album, song.artist, result))
  );
}

export function SearchPage() {
  const { t } = useI18n();
  const { libraries, active } = useLibraryScope();
  const scope = active?.id;
  const [query, setQuery] = useState("");
  const [submitted, setSubmitted] = useState("");
  const { data: value, error } = useQuery({
    ...searchQuery(submitted, scope),
    // Poll gently while a result is on screen: an approved request imports
    // and is scanned in the background, and the card must leave "not in your
    // library" as soon as the library knows the album, without a re-search.
    refetchInterval: submitted ? 10_000 : false,
  });
  // The sidecar exists only where an operator deployed it. Ask before asking
  // it anything: a server without one must not send every search to a route
  // that answers the web shell rather than JSON.
  const capabilities = useQuery(capabilitiesQuery());
  const acquisitionAvailable = capabilities.data?.acquisition === true;
  // The same needle, asked of the acquisition sidecar. Its own answer and its
  // own failure: a search the library cannot answer must not be a search that
  // failed, and the indexers are where the missing thing is found.
  const { data: releases, isLoading: acquiring } = useQuery(
    acquisitionSearchQuery(submitted, acquisitionAvailable),
  );

  /**
   * The question follows the typing, once the typing pauses.
   *
   * The screen used to wait for a click, so a search was a decision rather
   * than a reflex. Asking on every keystroke is the other mistake: one round
   * trip per letter, and the server answering six questions to satisfy one.
   *
   * `submitted` is in the dependencies so a needle that has already been
   * asked — the submit button beat the timer to it — schedules nothing.
   * Clearing the box settles on the empty needle, which `searchQuery` holds
   * disabled rather than asking the server for everything.
   */
  useEffect(() => {
    const needle = query.trim();
    if (needle === submitted) return;
    const timer = setTimeout(() => setSubmitted(needle), SEARCH_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [query, submitted]);

  const libraryEmpty =
    value != null &&
    value.artists.length === 0 &&
    value.albums.length === 0 &&
    value.songs.length === 0;
  // The sidecar answers with MusicBrainz release groups; some are already
  // here. The section is "not in your library", so those leave it — a newly
  // imported album falls out on the next poll rather than staying forever.
  const missing = (releases ?? []).filter(
    (result) => !value || !alreadyInLibrary(result, value.albums, value.songs),
  );
  const releasesEmpty = missing.length === 0;

  return (
    <section>
      <PageHeader
        kicker={t("nav.group.library")}
        title={t("nav.search")}
        detail={t("search.detail")}
      />
      {/* Said only where it is a fact worth saying. This screen used to warn
          that it covered every library, because it did; it is scoped like the
          others now, and an account with one library is not choosing. */}
      {libraries.length > 1 && active ? (
        <p className="muted scope-note">
          {t("search.thisLibrary", { library: active.name })}
        </p>
      ) : null}
      <form
        className="search"
        onSubmit={(event) => {
          event.preventDefault();
          setSubmitted(query.trim());
        }}
      >
        <input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder={t("search.placeholder")}
          aria-label={t("search.query")}
        />
        <button type="submit">{t("nav.search")}</button>
      </form>
      {submitted && !value && <Loading error={error} />}
      {value && (
        <>
          {value.artists.length > 0 && (
            <>
              <h3>{t("nav.artists")}</h3>
              <ul className="list">
                {value.artists.map((artist) => (
                  <li key={artist.id}>
                    <Link
                      to="/artists/$artistId"
                      params={{ artistId: artist.id }}
                    >
                      {artist.name}
                    </Link>
                  </li>
                ))}
              </ul>
            </>
          )}
          {value.albums.length > 0 && (
            <>
              <h3>{t("nav.albums")}</h3>
              <AlbumGrid albums={value.albums} />
            </>
          )}
          {value.songs.length > 0 && (
            <>
              <h3>{t("search.tracks")}</h3>
              <SongTable songs={value.songs} />
            </>
          )}
          {/* The indexers' answer sits under the library's, styled as its own
              table. When the library found nothing, this is the whole screen;
              when it found something, this is the other versions a person may
              prefer. Asking is one click, and no page is left to visit. */}
          <AcquisitionResults
            results={missing}
            searching={submitted.length > 0 && acquiring}
            libraryId={scope}
          />
          {libraryEmpty && releasesEmpty && !acquiring && (
            <p className="muted">{t("search.empty")}</p>
          )}
        </>
      )}
    </section>
  );
}
