import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type FormEvent, useId, useRef, useState } from "react";

import {
  ApiError,
  type PodcastDirectoryListing,
  type PodcastDirectoryShow,
  type PodcastDirectoryStatus,
  podcastShowArtworkId,
  sessionGeneration,
  subscribeDirectoryShow,
} from "../../api";
import {
  PODCAST_DIRECTORY_LISTINGS,
  podcastDirectoryListingQuery,
  podcastsQuery,
} from "../../api/queries";
import { Artwork } from "../../components/artwork/artwork";
import { ListRoom, useWindowed } from "../../components/catalog/windowed";
import { Icon } from "../../components/layout/icons";
import { useReload } from "../../components/layout/page-shell";
import {
  countryName,
  directoryRefusal,
  GENRE_NAMES,
} from "../../lib/podcast-directory";
import { useI18n } from "../../state/i18n";

/** The longest term the server reads. */
const TERM_LENGTH = 100;

/**
 * The podcast directory (RFC-034): the chart of the server's country, the
 * chart of a genre, or what a search finds, each show followed in one click.
 *
 * Every account sees it while podcasts are on. Subscribing is not a private
 * act — the show joins the server's one list, for everybody — so the page
 * says so before the button and again once it is done, and tells an account
 * that manages nothing that the episodes play once an administrator has
 * downloaded them.
 */
export function PodcastDirectory({
  status,
  canManage,
  onOpen,
}: {
  status: PodcastDirectoryStatus;
  canManage: boolean;
  /** Opens a channel's episodes, on the page's other view. */
  onOpen: (channelId: string) => void;
}) {
  const { t, locale } = useI18n();
  const ids = useId();
  const queryClient = useQueryClient();
  const reloadChannels = useReload(podcastsQuery().queryKey);
  const [typed, setTyped] = useState("");
  const [term, setTerm] = useState("");
  const [genre, setGenre] = useState<number | null>(null);
  const [subscribing, setSubscribing] = useState<number | null>(null);
  // The state disables the buttons on the next render; this refuses a second
  // click that lands before it.
  const subscribingNow = useRef(false);
  const [notice, setNotice] = useState<{ text: string; error: boolean } | null>(
    null,
  );
  const listing = podcastDirectoryListingQuery(term, genre);
  const results = useQuery(listing);
  const shows = results.data?.shows ?? [];
  const rows = useWindowed<HTMLUListElement>({
    name: "podcast-directory",
    count: shows.length,
    estimate: 73,
  });

  const genres = status.genres
    .filter((id) => GENRE_NAMES[id] !== undefined)
    .map((id) => ({ id, name: t(GENRE_NAMES[id]) }))
    .sort((a, b) => a.name.localeCompare(b.name, locale));

  const refusal = (error: unknown) =>
    error instanceof ApiError
      ? t(directoryRefusal(error.status, error.code))
      : t(directoryRefusal(null, undefined));

  const search = (event: FormEvent) => {
    event.preventDefault();
    const asked = typed.trim();
    setNotice(null);
    // The same question again after a failure asks again: an unchanged term
    // is the same query, which would otherwise keep its error.
    if (asked === term) {
      if (results.isError) void results.refetch();
      return;
    }
    setTerm(asked);
  };

  /** A genre's chart, or the country's: what a search is left for. */
  const chart = (next: number | null) => {
    setNotice(null);
    setGenre(next);
    setTerm("");
    setTyped("");
  };

  const subscribe = async (show: PodcastDirectoryShow) => {
    if (subscribingNow.current) return;
    subscribingNow.current = true;
    setSubscribing(show.id);
    setNotice(null);
    // Whose list this is for: an answer that arrives after the session
    // changed belongs to an account no longer here.
    const generation = sessionGeneration;
    try {
      const channel = await subscribeDirectoryShow(show.id);
      if (generation !== sessionGeneration) return;
      // Followed at once in every list held, the one shown and the ones
      // come back to, without asking the directory again for a question the
      // account is counted for.
      queryClient.setQueriesData<PodcastDirectoryListing>(
        { queryKey: PODCAST_DIRECTORY_LISTINGS },
        (known) =>
          known && {
            shows: known.shows.map((listed) =>
              listed.id === show.id
                ? { ...listed, channel_id: channel.id }
                : listed,
            ),
          },
      );
      reloadChannels();
      setNotice({
        text: canManage
          ? t("podcasts.discover.added", { title: show.title })
          : `${t("podcasts.discover.added", { title: show.title })} ${t("podcasts.discover.listener")}`,
        error: false,
      });
    } catch (refused) {
      if (generation !== sessionGeneration) return;
      setNotice({ text: refusal(refused), error: true });
    } finally {
      subscribingNow.current = false;
      setSubscribing(null);
    }
  };

  return (
    <section className="podcast-directory" aria-labelledby={`${ids}-title`}>
      <h2 id={`${ids}-title`}>
        {term
          ? t("podcasts.discover.resultsFor", { term })
          : t("podcasts.discover.chart", {
              country: countryName(status.country, locale),
            })}
      </h2>
      <p className="muted">{t("podcasts.discover.detail")}</p>
      <form className="directory-filters" onSubmit={search}>
        <label>
          <span>{t("podcasts.discover.search")}</span>
          <input
            type="search"
            value={typed}
            maxLength={TERM_LENGTH}
            onChange={(event) => setTyped(event.target.value)}
          />
        </label>
        <label>
          <span>{t("podcasts.discover.genre")}</span>
          <select
            value={term ? "" : (genre ?? "")}
            onChange={(event) =>
              chart(event.target.value ? Number(event.target.value) : null)
            }
          >
            <option value="">{t("podcasts.discover.allGenres")}</option>
            {genres.map((entry) => (
              <option key={entry.id} value={entry.id}>
                {entry.name}
              </option>
            ))}
          </select>
        </label>
        <button type="submit" disabled={!typed.trim()}>
          {t("podcasts.discover.find")}
        </button>
        {term ? (
          <button type="button" onClick={() => chart(genre)}>
            {t("podcasts.discover.backToChart")}
          </button>
        ) : null}
      </form>
      {/* Said before the button: what it does is not for this account alone. */}
      <p id={`${ids}-shared`} className="muted">
        {t("podcasts.discover.shared")}
        {canManage ? "" : ` ${t("podcasts.discover.listener")}`}
      </p>
      {notice ? (
        <p
          className={notice.error ? "error" : "muted"}
          role={notice.error ? "alert" : "status"}
        >
          {notice.text}
        </p>
      ) : null}
      {results.isError ? (
        <p className="error" role="alert">
          {/* A list is refused for a budget or not answered; the other
              refusals are a subscription's. */}
          {results.error instanceof ApiError && results.error.status === 429
            ? refusal(results.error)
            : t("podcasts.discover.unreached")}{" "}
          <button
            type="button"
            disabled={results.isFetching}
            onClick={() => void results.refetch()}
          >
            {t("podcasts.discover.retry")}
          </button>
        </p>
      ) : results.isPending ? (
        <p className="muted" role="status">
          {t("podcasts.discover.loading")}
        </p>
      ) : shows.length === 0 ? (
        <p className="muted" role="status">
          {t("podcasts.discover.none")}
        </p>
      ) : (
        <ul
          className="directory-list"
          aria-label={t("podcasts.discover.results")}
          ref={rows.list}
          {...rows.focus}
        >
          {rows.entries.map((entry) => {
            if (entry.kind === "room") {
              return <ListRoom key={entry.key} height={entry.height} />;
            }
            const show = shows[entry.index];
            const details = [
              show.author,
              show.episode_count === null
                ? null
                : t("podcasts.episodes", { count: show.episode_count }),
              show.explicit ? t("podcasts.discover.explicit") : null,
            ].filter(Boolean);
            return (
              <li
                key={show.id}
                className="directory-row podcast-show"
                {...rows.item(entry)}
                aria-setsize={rows.windowed ? shows.length : undefined}
                aria-posinset={rows.windowed ? entry.index + 1 : undefined}
              >
                {/* Fetched by the server from the directory's image host,
                    which the browser never asks. */}
                <Artwork
                  artworkId={
                    show.has_artwork ? podcastShowArtworkId(show.id) : null
                  }
                  title={show.title}
                  className="resource-cover"
                  placeholder={<Icon name="podcasts" size={20} />}
                />
                <div className="directory-copy">
                  <strong>{show.title}</strong>
                  {details.length ? (
                    <span className="muted">{details.join(" · ")}</span>
                  ) : null}
                </div>
                <div className="directory-actions">
                  {show.channel_id ? (
                    <button
                      type="button"
                      aria-label={t("podcasts.discover.openNamed", {
                        title: show.title,
                      })}
                      onClick={() => onOpen(show.channel_id as string)}
                    >
                      {t("podcasts.discover.open")}
                    </button>
                  ) : (
                    <button
                      type="button"
                      disabled={subscribing !== null}
                      aria-label={t("podcasts.discover.subscribeTo", {
                        title: show.title,
                      })}
                      aria-describedby={`${ids}-shared`}
                      onClick={() => void subscribe(show)}
                    >
                      {subscribing === show.id
                        ? t("podcasts.discover.subscribing")
                        : t("podcasts.subscribe")}
                    </button>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
