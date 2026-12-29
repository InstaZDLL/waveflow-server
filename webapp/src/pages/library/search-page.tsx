import { useQuery } from "@tanstack/react-query";
import { Link, useSearch } from "@tanstack/react-router";

import { RELEASE_KIND } from "../../api";
import {
  CAPABILITIES_FRESH_MS,
  requestCapabilitiesQuery,
  searchQuery,
} from "../../api/queries";
import { AlbumGrid } from "../../components/catalog/album-grid";
import { RecordRequests } from "../../components/catalog/record-requests";
import { SongTable } from "../../components/catalog/song-table";
import { Loading, PageHeader } from "../../components/layout/page-shell";
import { useI18n } from "../../state/i18n";
import { useLibraryScope } from "../../state/library-scope";
import { SEARCH_FIELD, useSearchNeedle } from "../../state/search-needle";

export function SearchPage() {
  const { t } = useI18n();
  const { libraries, active } = useLibraryScope();
  const scope = active?.id;
  // The question is the address's, `?q=`: the shell's search field writes it
  // there once the typing pauses (`SearchNeedleProvider`), from the top bar
  // or from this page's own form, which is the same text.
  const needle = useSearchNeedle();
  const submitted = useSearch({
    strict: false,
    select: (search) => (typeof search.q === "string" ? search.q.trim() : ""),
  });
  const { data: value, error } = useQuery(searchQuery(submitted, scope));
  // Whether the active library takes requests for a record, and a worker
  // could fetch one (RFC-033): where it does, a search ends with the records
  // it does not hold. Elsewhere nothing is shown and nothing is asked. Read
  // again while this page is up, since it says whether a worker is online.
  const capabilities = useQuery({
    ...requestCapabilitiesQuery(),
    refetchInterval: CAPABILITIES_FRESH_MS,
  });
  const offer = capabilities.data?.libraries
    .find((library) => library.library_id === scope)
    ?.job_kinds.find((kind) => kind.kind === RELEASE_KIND);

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
      {/* Drawn where the top bar is not, on a phone: beside the rail the
          bar's field is this one, and two would be two ways to ask. */}
      <form
        className="search page-search"
        onSubmit={(event) => {
          event.preventDefault();
          needle.submit();
        }}
      >
        <input
          {...{ [SEARCH_FIELD]: "" }}
          value={needle.text}
          onChange={(event) => needle.setText(event.target.value)}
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
          {value.artists.length === 0 &&
            value.albums.length === 0 &&
            value.songs.length === 0 && (
              <p className="muted">{t("search.empty")}</p>
            )}
          {offer && scope ? (
            <RecordRequests
              // Another search starts the section over.
              key={`${scope} ${submitted}`}
              query={submitted}
              libraryId={scope}
              offer={offer}
            />
          ) : null}
        </>
      )}
    </section>
  );
}
