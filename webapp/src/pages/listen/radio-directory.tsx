import {
  useInfiniteQuery,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { type FormEvent, useId, useRef, useState } from "react";

import {
  ApiError,
  addDirectoryStation,
  DIRECTORY_PAGE_SIZE,
  type DirectoryFilter,
  type DirectoryStation,
  listDirectoryStations,
  type RadioStation,
  sessionGeneration,
} from "../../api";
import {
  radioDirectoryCountriesQuery,
  radioDirectoryStatusQuery,
  radioDirectoryTagsQuery,
  radioStationsQuery,
} from "../../api/queries";
import { Icon } from "../../components/layout/icons";
import { useReload } from "../../components/layout/page-shell";
import { isBlockedAsMixedContent } from "../../lib/radio-address";
import { usePlayer } from "../../player/player";
import { useI18n } from "../../state/i18n";

/**
 * Why a directory station cannot play in this browser, or `null` when it can.
 *
 * Not every browser plays HLS natively — the player is asked, not the
 * browser's name — and a clear-text stream on a page served over TLS is
 * blocked outright. Either way the station is marked and
 * neither played nor added from here, rather than added to fail later.
 */
export function directoryRefusal(
  station: Pick<DirectoryStation, "stream_url" | "hls">,
  pageProtocol: string,
  playsHls: boolean,
): "hls" | "mixed" | null {
  if (station.hls && !playsHls) return "hls";
  if (isBlockedAsMixedContent(station.stream_url, pageProtocol)) return "mixed";
  return null;
}

/** Whether this browser's player takes HLS without a script. */
function browserPlaysHls(): boolean {
  return (
    document
      .createElement("audio")
      .canPlayType("application/vnd.apple.mpegurl") !== ""
  );
}

/**
 * The station the player is handed for a directory result that is not kept:
 * no image (the browser never loads one from the station's host) and an id
 * that cannot collide with a kept station's.
 */
function liveStation(station: DirectoryStation): RadioStation {
  return {
    id: `directory:${station.id}`,
    name: station.name,
    stream_url: station.stream_url,
    homepage_url: station.homepage_url,
    image_url: null,
    artwork_hash: null,
    created_at: 0,
    updated_at: 0,
  };
}

/**
 * The radio-browser.info directory, below the account's own stations: the
 * most played or trending stations, by genre, by country or by name, each
 * one played or added in one click. Shown only when the server has it on;
 * the server asks the directory, never the browser.
 */
export function RadioDirectory({ kept }: { kept: RadioStation[] }) {
  const { t } = useI18n();
  const player = usePlayer();
  const ids = useId();
  const status = useQuery(radioDirectoryStatusQuery());
  const enabled = status.data?.enabled === true;
  const tags = useQuery({ ...radioDirectoryTagsQuery(), enabled });
  const countries = useQuery({ ...radioDirectoryCountriesQuery(), enabled });
  const queryClient = useQueryClient();
  const reloadKept = useReload(radioStationsQuery().queryKey);
  const [filter, setFilter] = useState<DirectoryFilter>({ order: "popular" });
  const [typed, setTyped] = useState("");
  const [adding, setAdding] = useState<string | null>(null);
  // The state disables the buttons on the next render; this refuses a second
  // click that lands before it, which would add the station twice.
  const addingNow = useRef(false);
  const [addError, setAddError] = useState<string | null>(null);
  // A station changed in the directory, and the list read again to show it
  // failed: the error offers to read it again.
  const [unrefreshed, setUnrefreshed] = useState(false);
  const results = useInfiniteQuery({
    queryKey: ["radio-directory", "stations", filter],
    queryFn: ({ pageParam }) => listDirectoryStations(filter, pageParam),
    initialPageParam: 0,
    getNextPageParam: (last, pages) =>
      last.has_more ? pages.length * DIRECTORY_PAGE_SIZE : undefined,
    enabled,
  });
  if (status.isError) {
    // Not knowing is not "off": say so, and let the reader ask again.
    return (
      <section className="radio-directory" aria-labelledby={`${ids}-title`}>
        <h2 id={`${ids}-title`}>{t("radio.directory.title")}</h2>
        <p className="error" role="alert">
          {t("radio.directory.unreached")}{" "}
          <button type="button" onClick={() => void status.refetch()}>
            {t("radio.directory.retry")}
          </button>
        </p>
      </section>
    );
  }
  if (!enabled) return null;

  const playsHls = browserPlaysHls();
  const keptAddresses = new Set(kept.map((station) => station.stream_url));
  const live = player.aside?.kind === "live" ? player.aside.station : null;
  const playingId = live && player.asidePlaying ? live.id : null;
  // A station listed on two pages appears once.
  const seen = new Set<string>();
  const stations = (results.data?.pages ?? [])
    .flatMap((page) => page.stations)
    .filter((station) => !seen.has(station.id) && seen.add(station.id));

  // A refusal for the hour's questions is not a directory that failed to
  // answer: trying again in a moment would be refused the same way.
  const failure = (error: unknown) =>
    error instanceof ApiError && error.status === 429
      ? t("radio.directory.budgetSpent")
      : t("radio.directory.unreached");

  const search = (event: FormEvent) => {
    event.preventDefault();
    const q = typed.trim() || undefined;
    // The same search again after a failure asks again: an unchanged filter
    // is the same query, which would otherwise keep its error.
    if (q === filter.q) {
      if (results.isError) void results.refetch();
      return;
    }
    setFilter({ ...filter, q });
  };

  // Reads the list again after a station changed, and says so only once the
  // list shown is the new one.
  const refreshChanged = async (generation: number) => {
    const again = await results.refetch();
    if (generation !== sessionGeneration) return;
    setUnrefreshed(again.isError);
    setAddError(
      again.isError ? failure(again.error) : t("radio.directory.changed"),
    );
  };

  const add = async (station: DirectoryStation) => {
    if (addingNow.current) return;
    addingNow.current = true;
    setAdding(station.id);
    setAddError(null);
    setUnrefreshed(false);
    // Whose list this add is for: an answer that arrives after the session
    // changed belongs to an account no longer here, and the cache is now the
    // next account's.
    const generation = sessionGeneration;
    try {
      const created = await addDirectoryStation(station.id, station.stream_url);
      if (generation !== sessionGeneration) return;
      // Kept at once, before the buttons are given back: the list is read
      // again below, and until it answers the station would look addable a
      // second time.
      queryClient.setQueryData<RadioStation[]>(
        radioStationsQuery().queryKey,
        (known) => [...(known ?? []), created],
      );
      reloadKept();
    } catch (refused) {
      if (generation !== sessionGeneration) return;
      const answered = refused instanceof ApiError ? refused.status : null;
      if (answered === 412) {
        // The directory changed the station since it was shown: show the
        // list again, so what is offered is what would be added. The buttons
        // stay held until it is.
        await refreshChanged(generation);
        return;
      }
      setAddError(
        answered === 409
          ? t("radio.full")
          : answered === 429
            ? t("radio.directory.budgetSpent")
            : t("radio.directory.addError"),
      );
    } finally {
      addingNow.current = false;
      setAdding(null);
    }
  };

  return (
    <section className="radio-directory" aria-labelledby={`${ids}-title`}>
      <h2 id={`${ids}-title`}>{t("radio.directory.title")}</h2>
      <p className="muted">{t("radio.directory.detail")}</p>
      <form className="directory-filters" onSubmit={search}>
        <label>
          <span>{t("radio.directory.search")}</span>
          <input
            type="search"
            value={typed}
            maxLength={100}
            onChange={(event) => setTyped(event.target.value)}
          />
        </label>
        <label>
          <span>{t("radio.directory.order")}</span>
          <select
            value={filter.order}
            onChange={(event) =>
              setFilter({
                ...filter,
                order:
                  event.target.value === "trending" ? "trending" : "popular",
              })
            }
          >
            <option value="popular">{t("radio.directory.popular")}</option>
            <option value="trending">{t("radio.directory.trending")}</option>
          </select>
        </label>
        <label>
          <span>{t("radio.directory.genre")}</span>
          <select
            value={filter.tag ?? ""}
            onChange={(event) =>
              setFilter({ ...filter, tag: event.target.value || undefined })
            }
          >
            <option value="">{t("radio.directory.anyGenre")}</option>
            {(tags.data ?? []).map((tag) => (
              <option key={tag.name} value={tag.name}>
                {tag.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          <span>{t("radio.directory.country")}</span>
          <select
            value={filter.country ?? ""}
            onChange={(event) =>
              setFilter({ ...filter, country: event.target.value || undefined })
            }
          >
            <option value="">{t("radio.directory.anyCountry")}</option>
            {(countries.data ?? []).map((country) => (
              <option key={country.code} value={country.code}>
                {country.name}
              </option>
            ))}
          </select>
        </label>
        <button type="submit">{t("radio.directory.find")}</button>
      </form>
      {tags.isError || countries.isError ? (
        <p className="muted" role="status">
          {t("radio.directory.filtersUnreached")}{" "}
          <button
            type="button"
            onClick={() => {
              if (tags.isError) void tags.refetch();
              if (countries.isError) void countries.refetch();
            }}
          >
            {t("radio.directory.retry")}
          </button>
        </p>
      ) : null}
      {addError ? (
        <p className="error" role="alert">
          {addError}
          {unrefreshed ? (
            <>
              {" "}
              <button
                type="button"
                disabled={results.isFetching}
                onClick={() => void refreshChanged(sessionGeneration)}
              >
                {t("radio.directory.retry")}
              </button>
            </>
          ) : null}
        </p>
      ) : null}
      {results.isError && stations.length === 0 ? (
        <p className="error" role="alert">
          {failure(results.error)}{" "}
          <button
            type="button"
            disabled={results.isFetching}
            onClick={() => void results.refetch()}
          >
            {t("radio.directory.retry")}
          </button>
        </p>
      ) : results.isPending ? (
        <p className="muted" role="status">
          {t("radio.directory.loading")}
        </p>
      ) : stations.length === 0 ? (
        <p className="muted" role="status">
          {t("radio.directory.none")}
        </p>
      ) : (
        <ul
          className="directory-list"
          aria-label={t("radio.directory.results")}
        >
          {stations.map((station) => {
            const refusal = directoryRefusal(
              station,
              window.location.protocol,
              playsHls,
            );
            const playing = playingId === `directory:${station.id}`;
            const isKept = keptAddresses.has(station.stream_url);
            const details = [
              station.country_code,
              station.tags.slice(0, 3).join(", "),
              [
                station.codec,
                station.bitrate ? `${station.bitrate} kbit/s` : null,
              ]
                .filter(Boolean)
                .join(" "),
            ].filter(Boolean);
            return (
              <li key={station.id} className="directory-row">
                <div className="directory-copy">
                  <strong>{station.name}</strong>
                  {details.length ? (
                    <span className="muted">{details.join(" · ")}</span>
                  ) : null}
                  {refusal ? (
                    <span className="muted station-note">
                      {refusal === "hls"
                        ? t("radio.directory.hls")
                        : t("radio.mixedContent")}
                    </span>
                  ) : null}
                </div>
                <div className="directory-actions">
                  <button
                    type="button"
                    className="round-play"
                    disabled={refusal !== null}
                    aria-pressed={playing}
                    aria-label={
                      playing
                        ? t("radio.stopNamed", { name: station.name })
                        : t("radio.listenTo", { name: station.name })
                    }
                    onClick={() =>
                      playing
                        ? player.toggleAside()
                        : player.playLive(liveStation(station))
                    }
                  >
                    <Icon name={playing ? "stop" : "play"} size={16} filled />
                  </button>
                  <button
                    type="button"
                    disabled={refusal !== null || isKept || adding !== null}
                    onClick={() => void add(station)}
                  >
                    {isKept
                      ? t("radio.directory.kept")
                      : adding === station.id
                        ? t("radio.directory.adding")
                        : t("radio.directory.add")}
                  </button>
                </div>
              </li>
            );
          })}
        </ul>
      )}
      {results.isFetchNextPageError ? (
        <p className="error" role="alert">
          {failure(results.error)}
        </p>
      ) : null}
      {results.hasNextPage ? (
        <div className="actions list-more">
          <button
            type="button"
            disabled={results.isFetchingNextPage}
            onClick={() => void results.fetchNextPage()}
          >
            {t("radio.directory.more")}
          </button>
        </div>
      ) : null}
    </section>
  );
}
