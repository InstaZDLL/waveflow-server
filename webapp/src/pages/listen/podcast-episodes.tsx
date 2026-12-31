import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";

import {
  ApiError,
  deletePodcastEpisode,
  downloadPodcastEpisode,
  formatDuration,
  type PodcastDownloads,
  type PodcastEpisode,
  removePodcastDownload,
} from "../../api";
import { podcastChannelQuery, podcastsQuery } from "../../api/queries";
import { Artwork } from "../../components/artwork/artwork";
import { Icon } from "../../components/layout/icons";
import {
  EmptyState,
  Loading,
  useReload,
} from "../../components/layout/page-shell";
import {
  ActionMenu,
  type ActionMenuItem,
} from "../../components/menus/action-menu";
import { resumeSeconds } from "../../lib/aside";
import {
  awaitsDownload,
  downloadRefusal,
  downloadStanding,
  episodeErrorSentence,
  formatBytes,
  formatShare,
  removalRefusal,
} from "../../lib/podcast-downloads";
import { usePlayer } from "../../player/player";
import { type TranslationKey, useI18n } from "../../state/i18n";

const statusKey = (status: PodcastEpisode["status"]) =>
  `podcasts.status.${status}` as TranslationKey;

/** How often an open channel is read again while one of its episodes downloads. */
const DOWNLOADING_POLL_MS = 2000;

/**
 * How long the page looks for a download the server accepted and that no
 * read has shown yet: the read after the request can fail, and nothing in
 * the episodes it holds then says that one is on its way.
 */
const ASKED_WATCH_MS = 60_000;

/**
 * The episodes of the open channel, and what this account may do with each.
 *
 * Which buttons an episode shows is the server's to say (RFC-035): **Download**
 * from its `can_download`, **Remove the download** from its
 * `can_remove_download`. The page works neither out, because the answer
 * depends on who asked for the copy and on where the channel came from, which
 * it does not hold. **Delete** stays an administrator's: the episode leaves
 * the list for good, where removing the download leaves it to be asked for
 * again.
 */
export function ChannelEpisodes({
  channelId,
  canManage,
  downloads,
}: {
  channelId: string;
  canManage: boolean;
  downloads: PodcastDownloads;
}) {
  const { t, locale } = useI18n();
  const player = usePlayer();
  const queryClient = useQueryClient();
  // A download is asked for and answered at once; the episode is ready
  // later. While one is on its way the channel is read again, so that it
  // becomes playable without the reader asking.
  const asked = useRef(new Map<string, number>());
  const { data: channel, error } = useQuery({
    ...podcastChannelQuery(channelId),
    refetchInterval: (query) =>
      awaitsDownload(query.state.data?.episodes, asked.current, Date.now())
        ? DOWNLOADING_POLL_MS
        : false,
  });
  // The overview too: it holds this account's share, which a download or a
  // copy given back changes. Its key is the channel's prefix.
  const reload = useReload(podcastsQuery().queryKey);
  const [message, setMessage] = useState<string | null>(null);
  // One request at a time: a second click on a button whose first is still
  // on its way would be answered for an episode that has already changed,
  // and say that what just worked did not.
  const acting = useRef(false);
  const [busy, setBusy] = useState(false);
  // The episode in the bar, if it is one; whether it plays is the player's.
  const current =
    player.aside?.kind === "episode" ? player.aside.episode : null;

  // What this account's copies occupy changes with the state of an episode,
  // and the share is read apart from the episodes: it is read again each
  // time a state here differs from the one before. Not only when a download
  // seen on its way ends: a short one can end between the two reads, and
  // the episodes then say stored beside a share that does not count it. The
  // first read of a channel counts as a change, for a download that ended
  // while another channel was open.
  const held = downloads.limit_bytes !== undefined;
  const states = channel
    ? (channel.episodes ?? [])
        .map((episode) => `${episode.id}:${episode.status}`)
        .join("|")
    : null;
  const before = useRef<string | null>(null);
  useEffect(() => {
    if (!held || states === null) return;
    if (states !== before.current) {
      void queryClient.invalidateQueries({
        queryKey: podcastsQuery().queryKey,
        exact: true,
      });
    }
    before.current = states;
  }, [held, states, queryClient]);

  async function act(
    action: () => Promise<void>,
    refusal: (
      status: number | null,
      code: string | undefined,
    ) => TranslationKey,
  ) {
    if (acting.current) return;
    acting.current = true;
    setBusy(true);
    setMessage(null);
    try {
      await action();
    } catch (failure) {
      setMessage(
        t(
          failure instanceof ApiError
            ? refusal(failure.status, failure.code)
            : refusal(null, undefined),
        ),
      );
    }
    // Read again after a refusal too: what the episode may be asked has
    // changed, or the request would have gone through. The buttons come
    // back with what was read, so that none is pressed for a state gone.
    try {
      await queryClient.invalidateQueries({
        queryKey: podcastsQuery().queryKey,
      });
    } finally {
      acting.current = false;
      setBusy(false);
    }
  }

  if (!channel) return <Loading error={error} />;
  const episodes = channel.episodes ?? [];
  // The server gives the figures to an account that is not an
  // administrator, downloads closed or not. Open, it reads what it uses of
  // what it may. Closed, there is no share to speak of, and the limit may be
  // nothing at all: only what the copies it kept take is said, since it may
  // still give them back, and nothing when it kept none.
  const used = downloads.used_bytes;
  const limit = downloads.limit_bytes;
  const share =
    used === undefined || limit === undefined
      ? null
      : downloads.allowed
        ? t("podcasts.download.share", {
            used: formatBytes(used, locale),
            limit: formatBytes(limit, locale),
          })
        : used > 0
          ? t("podcasts.download.held", { used: formatBytes(used, locale) })
          : null;

  return (
    <section
      id="podcast-panel"
      className="podcast-episodes"
      aria-labelledby="podcast-title"
    >
      <header className="podcast-heading">
        <Artwork
          artworkId={channel.artwork_hash}
          title={channel.title}
          className="podcast-cover"
          placeholder={<Icon name="podcasts" size={40} />}
        />
        <div className="resource-copy">
          <h3 id="podcast-title">{channel.title}</h3>
          {channel.description ? (
            <p className="muted">{channel.description}</p>
          ) : null}
          {share ? <p className="muted podcast-share">{share}</p> : null}
        </div>
        {canManage ? (
          <button type="button" onClick={() => reload()}>
            {t("podcasts.reload")}
          </button>
        ) : null}
      </header>
      {message ? (
        <p className="error" role="alert">
          {message}
        </p>
      ) : null}
      {current?.channel_id === channelId && player.asideError ? (
        <p className="error">{t("podcasts.playbackError")}</p>
      ) : null}
      {episodes.length ? (
        <ul className="episode-list">
          {episodes.map((episode) => {
            const isPlaying = current?.id === episode.id && player.asidePlaying;
            const resume = resumeSeconds(episode);
            const standing = downloadStanding(episode);
            const sentence = episode.error
              ? episodeErrorSentence(episode.error)
              : null;
            const menu: ActionMenuItem[] = [];
            if (episode.can_remove_download) {
              menu.push({
                key: "remove",
                label: t("podcasts.removeDownload"),
                run: () => {
                  // Out of the bar, playing or paused: its file is going.
                  player.stopAside(episode.id);
                  void act(
                    () => removePodcastDownload(episode.id),
                    removalRefusal,
                  );
                },
              });
            }
            if (canManage && episode.status === "completed") {
              menu.push({
                key: "delete",
                label: t("common.delete"),
                danger: true,
                run: () => {
                  player.stopAside(episode.id);
                  void act(
                    () => deletePodcastEpisode(episode.id),
                    () => "podcasts.mutationError",
                  );
                },
              });
            }
            return (
              <li
                key={episode.id}
                className={current?.id === episode.id ? "active" : undefined}
              >
                {/* What the episode is for, first and always in the same
                    place: heard when it is here, asked for when it may be,
                    and a mark that says neither otherwise. */}
                {episode.status === "completed" ? (
                  <button
                    type="button"
                    className="round-play"
                    aria-label={
                      isPlaying
                        ? t("podcasts.pause", { title: episode.title })
                        : t("podcasts.play", { title: episode.title })
                    }
                    onClick={() =>
                      isPlaying
                        ? player.toggleAside()
                        : player.playEpisode(episode)
                    }
                  >
                    <Icon
                      name={isPlaying ? "pause" : "play"}
                      size={18}
                      filled
                    />
                  </button>
                ) : episode.can_download ? (
                  <button
                    type="button"
                    className="episode-download"
                    aria-label={t("podcasts.download")}
                    title={t("podcasts.download")}
                    disabled={busy}
                    onClick={() =>
                      void act(async () => {
                        await downloadPodcastEpisode(episode.id);
                        // Accepted: looked for until a read shows it.
                        asked.current.set(
                          episode.id,
                          Date.now() + ASKED_WATCH_MS,
                        );
                      }, downloadRefusal)
                    }
                  >
                    <Icon name="download" size={18} />
                  </button>
                ) : (
                  <span className="episode-idle" aria-hidden="true">
                    <Icon name={standing ? "download" : "podcasts"} size={18} />
                  </span>
                )}
                <div className="episode-copy">
                  <strong>{episode.title}</strong>
                  <span className="muted">
                    {episode.published_at
                      ? new Date(episode.published_at).toLocaleDateString()
                      : ""}
                    {episode.duration_ms
                      ? ` · ${formatDuration(episode.duration_ms)}`
                      : ""}
                    {` · ${
                      standing?.kind === "waiting"
                        ? t("podcasts.status.waiting")
                        : standing
                          ? t("podcasts.status.downloadingPart", {
                              progress:
                                standing.kind === "measured"
                                  ? formatShare(standing.share, locale)
                                  : formatBytes(standing.received, locale),
                            })
                          : t(statusKey(episode.status))
                    }`}
                    {episode.status === "error" && episode.error
                      ? ` (${sentence ? t(sentence) : episode.error})`
                      : ""}
                    {resume > 0
                      ? ` · ${t("podcasts.resumeAt", { time: formatDuration(resume * 1000) })}`
                      : ""}
                  </span>
                  {/* The bar says nothing the line above does not: it is
                      left out of what a screen reader announces, which
                      would otherwise read each step of it. With no share
                      to show it runs without one. */}
                  {standing ? (
                    <progress
                      className="podcast-progress"
                      aria-hidden="true"
                      max={1}
                      value={
                        standing.kind === "measured"
                          ? standing.share
                          : undefined
                      }
                    />
                  ) : null}
                </div>
                {/* What takes the copy away is behind the row's menu, as it
                    is on a station: a press that loses something is never
                    one press beside the one that plays. */}
                {menu.length ? (
                  <ActionMenu
                    label={t("podcasts.actions", { name: episode.title })}
                    disabled={busy}
                    items={menu}
                  />
                ) : null}
              </li>
            );
          })}
        </ul>
      ) : (
        <EmptyState message={t("podcasts.noEpisodes")} />
      )}
    </section>
  );
}
