import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { type FormEvent, useEffect, useRef, useState } from "react";

import {
  ApiError,
  type PodcastChannel,
  refreshPodcasts,
  sessionGeneration,
  subscribePodcast,
  unsubscribePodcast,
} from "../../api";
import {
  PODCAST_DIRECTORY_LISTINGS,
  podcastDirectoryStatusQuery,
  podcastsQuery,
} from "../../api/queries";
import { Artwork } from "../../components/artwork/artwork";
import { Icon } from "../../components/layout/icons";
import {
  EmptyState,
  Loading,
  PageHeader,
  useReload,
} from "../../components/layout/page-shell";
import { ActionMenu } from "../../components/menus/action-menu";
import { onMediaChange } from "../../lib/media-query";
import { forgetChannel } from "../../lib/podcast-listings";
import { useI18n } from "../../state/i18n";
import { PodcastDirectory } from "./podcast-directory";
import { ChannelEpisodes } from "./podcast-episodes";

/**
 * From this window width the channels and the open channel's episodes sit
 * side by side; below it they stack. The same breakpoint as the
 * `.podcast-workspace` rule in `styles.css`.
 */
const TWO_PANELS = "(min-width: 64rem)";

function twoPanelsQuery(): MediaQueryList | null {
  return typeof window.matchMedia === "function"
    ? window.matchMedia(TWO_PANELS)
    : null;
}

/** Whether the window is wide enough for the two panels. */
function useTwoPanels(): boolean {
  const [wide, setWide] = useState(() => twoPanelsQuery()?.matches ?? false);
  useEffect(() => {
    const query = twoPanelsQuery();
    if (!query) return;
    const onChange = () => setWide(query.matches);
    onChange();
    return onMediaChange(query, onChange);
  }, []);
  return wide;
}

/**
 * Podcasts (RFC-025): the channels this server is subscribed to and their
 * episodes.
 *
 * An episode is not a track: it has no album, it is not scrobbled, and the
 * queue the server keeps holds tracks only. So the player plays it aside from
 * the queue, as it does a radio station, and pauses the music under it. Its
 * position is the bookmark the server keeps for it, which the player writes
 * while it plays and this page reads back to say where it resumes.
 *
 * The open channel is `?channel=` in the address, so Back returns to the
 * channel before and a reload keeps the one being read. On a wide window the
 * episodes sit beside the channels, and the panel is never empty: with no
 * channel named, or one that is gone, it shows the first. On a narrow one the
 * episodes open under the list, and only when asked for, as they always have.
 */
export function PodcastsPage({
  channel,
  view,
}: {
  channel?: string;
  /** `discover` for the directory (RFC-034); the channels otherwise. */
  view?: "discover";
}) {
  const { t } = useI18n();
  const navigate = useNavigate();
  const wide = useTwoPanels();
  const { data: overview, error } = useQuery(podcastsQuery());
  // Not knowing whether the directory is on leaves the page as it was
  // without it: the channels are what the page is for.
  const { data: directory } = useQuery(podcastDirectoryStatusQuery());
  const reload = useReload(podcastsQuery().queryKey);
  const reloadListings = useReload(PODCAST_DIRECTORY_LISTINGS);
  const queryClient = useQueryClient();
  // A channel being read before it is opened, and whether this page is
  // still the one on screen when that read answers.
  const opening = useRef(false);
  const shown = useRef(true);
  // Where the page is, as the address says: what a read that began
  // elsewhere must not act on.
  const where = useRef("");
  where.current = `${view ?? ""}|${channel ?? ""}`;
  useEffect(() => {
    shown.current = true;
    return () => {
      shown.current = false;
    };
  }, []);
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  /** The feed field, which the empty state's action hands focus to. */
  const feedField = useRef<HTMLInputElement>(null);

  async function subscribe(event: FormEvent) {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setMessage(null);
    try {
      const created = await subscribePodcast(url.trim());
      setUrl("");
      choose(created.id);
      reload();
      // The feed may be one of a show a listing held offers to subscribe to.
      reloadListings();
    } catch (failure) {
      setMessage(
        failure instanceof ApiError && failure.status === 409
          ? t("podcasts.conflict")
          : failure instanceof ApiError && failure.status === 422
            ? t("podcasts.refused")
            : t("podcasts.subscribeError"),
      );
    } finally {
      setBusy(false);
    }
  }

  async function refresh() {
    setMessage(null);
    try {
      await refreshPodcasts();
      setMessage(t("podcasts.refreshing"));
    } catch {
      setMessage(t("podcasts.mutationError"));
    }
  }

  /** Opens a channel, or closes the open one, through the address. */
  function choose(id: string | null, replace = false) {
    void navigate({
      to: "/podcasts",
      search: id ? { channel: id } : {},
      replace,
    });
  }

  async function unsubscribe(gone: PodcastChannel) {
    if (busy) return;
    setBusy(true);
    setMessage(null);
    try {
      await unsubscribePodcast(gone.id);
      // Replaced rather than pushed: Back should not lead to a channel that
      // no longer exists.
      if (channel === gone.id) choose(null, true);
      reload();
      // A listing says which of its shows are followed, and is held for a
      // while: it stops offering to open this one now, and is read again.
      forgetChannel(queryClient, gone.id);
    } catch {
      setMessage(t("podcasts.mutationError"));
    } finally {
      setBusy(false);
    }
  }

  if (!overview) return <Loading error={error} />;

  const discoverable = overview.enabled && directory?.available === true;
  const discovering = discoverable && view === "discover";
  const discover = () =>
    void navigate({ to: "/podcasts", search: { view: "discover" } });
  // A listing can name a channel this page has not read: one another account
  // subscribed to since. The channels are read again before it is opened, or
  // the panel would show another show's episodes, or none.
  // And one it still does not hold after that is gone: the listing that
  // named it is read again, and nothing is opened in its place.
  // A read that failed says nothing of the channel: it is said, and the
  // listing is left as it is.
  const openFollowed = async (id: string) => {
    if (opening.current) return;
    if (!overview.channels.some((entry) => entry.id === id)) {
      opening.current = true;
      setMessage(null);
      const generation = sessionGeneration;
      const from = where.current;
      try {
        // A read already on its way began before this was asked, and may
        // not know of the channel: it is given up, so that the one judged
        // is one made for this.
        await queryClient.cancelQueries({
          queryKey: podcastsQuery().queryKey,
          exact: true,
        });
        const read = await queryClient.fetchQuery({
          ...podcastsQuery(),
          staleTime: 0,
        });
        // Answered for an account, or a page, no longer here, or for a
        // reader who went on to something else on this one meanwhile.
        if (generation !== sessionGeneration || !shown.current) return;
        if (from !== where.current) return;
        if (!read.channels.some((entry) => entry.id === id)) {
          forgetChannel(queryClient, id);
          return;
        }
      } catch {
        if (generation === sessionGeneration && shown.current) {
          setMessage(t("podcasts.mutationError"));
        }
        return;
      } finally {
        opening.current = false;
      }
    }
    choose(id);
  };
  const named = overview.channels.find((entry) => entry.id === channel);
  const open = named ?? (wide ? overview.channels[0] : undefined);
  const selected = open?.id ?? null;

  return (
    <section className="podcasts-page">
      <PageHeader
        kicker={t("nav.group.listen")}
        title={t("nav.podcasts")}
        detail={t("podcasts.detail")}
      >
        {overview.can_manage ? (
          <button type="button" onClick={() => void refresh()}>
            {t("podcasts.refresh")}
          </button>
        ) : null}
      </PageHeader>
      {overview.enabled ? null : <p className="muted">{t("podcasts.off")}</p>}
      {discoverable ? (
        <div className="podcast-views">
          <button
            type="button"
            aria-pressed={!discovering}
            onClick={() => choose(channel ?? null)}
          >
            {t("podcasts.channels")}
          </button>
          <button type="button" aria-pressed={discovering} onClick={discover}>
            {t("podcasts.discover")}
          </button>
        </div>
      ) : null}
      {overview.can_manage && !discovering ? (
        <div className="podcast-subscribe">
          <form
            className="podcast-subscribe-form"
            onSubmit={(event) => void subscribe(event)}
          >
            <input
              ref={feedField}
              type="url"
              value={url}
              onChange={(event) => setUrl(event.target.value)}
              placeholder="https://example.org/feed.xml"
              aria-label={t("podcasts.url")}
              aria-describedby="podcast-shared"
              required
              disabled={busy}
            />
            <button type="submit" disabled={busy || !url.trim()}>
              {t("podcasts.subscribe")}
            </button>
          </form>
          {/* One list per instance: a private feed's episodes reach every
              account once it is added, though its address does not. */}
          <p id="podcast-shared" className="muted">
            {t("podcasts.shared")}
          </p>
        </div>
      ) : null}
      {message ? (
        <p className="muted" role="status">
          {message}
        </p>
      ) : null}
      {discovering && directory ? (
        <PodcastDirectory
          status={directory}
          canListen={overview.downloads.allowed}
          onOpen={(id) => void openFollowed(id)}
        />
      ) : overview.channels.length ? (
        <div className="podcast-workspace">
          <ul className="podcast-channels" aria-label={t("podcasts.channels")}>
            {overview.channels.map((channel) => (
              <li
                key={channel.id}
                className={selected === channel.id ? "selected" : undefined}
              >
                {/* Fetched by the server into the artwork store: the feed's
                    own host is never asked by the browser. */}
                <Artwork
                  artworkId={channel.artwork_hash}
                  title={channel.title}
                  className="resource-cover"
                  placeholder={<Icon name="podcasts" size={22} />}
                />
                <div className="resource-copy">
                  <strong>{channel.title}</strong>
                  <span className="muted">
                    {t("podcasts.episodes", { count: channel.episode_count })}
                    {channel.status === "error"
                      ? ` · ${t("podcasts.failed", { reason: channel.error ?? "" })}`
                      : ""}
                  </span>
                </div>
                {/* One button, laid over the whole card: the card is what
                    opens the show. Beside the list, a channel is chosen
                    rather than toggled: the panel always shows one, so there
                    is nothing to hide. Focus stays on this button; the
                    status below says what the panel now holds. */}
                <button
                  type="button"
                  className="podcast-open"
                  aria-pressed={selected === channel.id}
                  aria-controls={
                    selected === channel.id ? "podcast-panel" : undefined
                  }
                  onClick={() =>
                    wide
                      ? choose(channel.id)
                      : choose(selected === channel.id ? null : channel.id)
                  }
                >
                  <span className="visually-hidden">
                    {selected === channel.id && !wide
                      ? t("podcasts.hide")
                      : t("podcasts.open")}
                  </span>
                  <Icon name="chevronRight" size={18} />
                </button>
                {overview.can_manage ? (
                  <ActionMenu
                    label={t("podcasts.actions", { name: channel.title })}
                    disabled={busy}
                    items={[
                      {
                        key: "unsubscribe",
                        label: t("podcasts.unsubscribe"),
                        danger: true,
                        run: () => void unsubscribe(channel),
                      },
                    ]}
                  />
                ) : null}
              </li>
            ))}
          </ul>
          {open ? (
            <ChannelEpisodes
              // Another channel is another list. The episode playing is the
              // player's, and carries on whichever list is open.
              key={open.id}
              channelId={open.id}
              canManage={overview.can_manage}
              downloads={overview.downloads}
            />
          ) : null}
        </div>
      ) : (
        // Said to everyone, since a reader meets this page empty too; only a
        // manager is offered the way out, which is the field above.
        <EmptyState
          icon="podcasts"
          message={t("podcasts.empty")}
          detail={t("podcasts.emptyDetail")}
        >
          {overview.can_manage ? (
            <button
              type="button"
              className="action-primary"
              onClick={() => feedField.current?.focus()}
            >
              {t("podcasts.addFirst")}
            </button>
          ) : null}
          {discoverable ? (
            <button type="button" onClick={discover}>
              {t("podcasts.discover.browse")}
            </button>
          ) : null}
        </EmptyState>
      )}
      {/* Said once the panel changes: a channel chosen from the list keeps
          focus on its button, so the new episodes are announced instead. */}
      <p className="visually-hidden" role="status">
        {open && !discovering
          ? t("podcasts.showing", { title: open.title })
          : ""}
      </p>
    </section>
  );
}
