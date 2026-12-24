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
import { resumeSeconds } from "../../lib/aside";
import {
  downloadRefusal,
  episodeErrorSentence,
  formatBytes,
  removalRefusal,
} from "../../lib/podcast-downloads";
import { usePlayer } from "../../player/player";
import { type TranslationKey, useI18n } from "../../state/i18n";

const statusKey = (status: PodcastEpisode["status"]) =>
  `podcasts.status.${status}` as TranslationKey;

/** How often an open channel is read again while one of its episodes downloads. */
const DOWNLOADING_POLL_MS = 4000;

const downloadingIn = (episodes: PodcastEpisode[] | undefined) =>
  (episodes ?? []).filter((episode) => episode.status === "downloading").length;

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
  const { data: channel, error } = useQuery({
    ...podcastChannelQuery(channelId),
    refetchInterval: (query) =>
      downloadingIn(query.state.data?.episodes) > 0
        ? DOWNLOADING_POLL_MS
        : false,
  });
  // The overview too: it holds this account's share, which a download or a
  // copy given back changes. Its key is the channel's prefix.
  const reload = useReload(podcastsQuery().queryKey);
  const [message, setMessage] = useState<string | null>(null);
  // The episode in the bar, if it is one; whether it plays is the player's.
  const current =
    player.aside?.kind === "episode" ? player.aside.episode : null;

  // A download that ends, well or not, changes what this account's copies
  // occupy: the share is read again when fewer episodes are on their way.
  // And once when a channel is opened by an account that has a share: a
  // download that ended while another channel was open was seen by nobody.
  const downloading = downloadingIn(channel?.episodes);
  const before = useRef(
    downloads.limit_bytes === undefined
      ? downloading
      : Number.POSITIVE_INFINITY,
  );
  useEffect(() => {
    if (downloading < before.current) {
      void queryClient.invalidateQueries({
        queryKey: podcastsQuery().queryKey,
        exact: true,
      });
    }
    before.current = downloading;
  }, [downloading, queryClient]);

  async function act(
    action: () => Promise<void>,
    refusal: (
      status: number | null,
      code: string | undefined,
    ) => TranslationKey,
  ) {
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
    // changed, or the request would have gone through.
    reload();
  }

  if (!channel) return <Loading error={error} />;
  const episodes = channel.episodes ?? [];
  const share =
    downloads.allowed &&
    downloads.used_bytes !== undefined &&
    downloads.limit_bytes !== undefined
      ? t("podcasts.download.share", {
          used: formatBytes(downloads.used_bytes, locale),
          limit: formatBytes(downloads.limit_bytes, locale),
        })
      : null;

  return (
    <section
      id="podcast-panel"
      className="collection podcast-episodes"
      aria-labelledby="podcast-title"
    >
      <header className="collection-header">
        <div className="resource-with-cover podcast-heading">
          <Artwork
            artworkId={channel.artwork_hash}
            title={channel.title}
            className="podcast-cover"
            placeholder={<Icon name="podcasts" size={32} />}
          />
          <div className="resource-copy">
            <h3 id="podcast-title">{channel.title}</h3>
            {channel.description ? (
              <p className="muted">{channel.description}</p>
            ) : null}
          </div>
        </div>
        {canManage ? (
          <button type="button" onClick={() => reload()}>
            {t("podcasts.reload")}
          </button>
        ) : null}
      </header>
      {share ? <p className="muted podcast-share">{share}</p> : null}
      {message ? (
        <p className="error" role="alert">
          {message}
        </p>
      ) : null}
      {current?.channel_id === channelId && player.asideError ? (
        <p className="error">{t("podcasts.playbackError")}</p>
      ) : null}
      {episodes.length ? (
        <ul className="resource-list">
          {episodes.map((episode) => {
            const isPlaying = current?.id === episode.id && player.asidePlaying;
            const resume = resumeSeconds(episode);
            const sentence = episode.error
              ? episodeErrorSentence(episode.error)
              : null;
            return (
              <li key={episode.id}>
                <div>
                  <strong>{episode.title}</strong>
                  <span className="muted">
                    {episode.published_at
                      ? new Date(episode.published_at).toLocaleDateString()
                      : ""}
                    {episode.duration_ms
                      ? ` · ${formatDuration(episode.duration_ms)}`
                      : ""}
                    {` · ${t(statusKey(episode.status))}`}
                    {episode.status === "error" && episode.error
                      ? ` (${sentence ? t(sentence) : episode.error})`
                      : ""}
                    {resume > 0
                      ? ` · ${t("podcasts.resumeAt", { time: formatDuration(resume * 1000) })}`
                      : ""}
                  </span>
                </div>
                {episode.status === "completed" ? (
                  <button
                    type="button"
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
                    <Icon name={isPlaying ? "pause" : "play"} />
                  </button>
                ) : episode.can_download ? (
                  <button
                    type="button"
                    onClick={() =>
                      void act(
                        () => downloadPodcastEpisode(episode.id),
                        downloadRefusal,
                      )
                    }
                  >
                    {t("podcasts.download")}
                  </button>
                ) : (
                  <span />
                )}
                {/* One cell for what takes the copy away, so that a row
                    holds three whoever reads it: an administrator has both. */}
                <span className="podcast-episode-actions">
                  {episode.can_remove_download ? (
                    <button
                      type="button"
                      onClick={() => {
                        // Out of the bar, playing or paused: its file is going.
                        player.stopAside(episode.id);
                        void act(
                          () => removePodcastDownload(episode.id),
                          removalRefusal,
                        );
                      }}
                    >
                      {t("podcasts.removeDownload")}
                    </button>
                  ) : null}
                  {canManage && episode.status === "completed" ? (
                    <button
                      type="button"
                      className="danger"
                      onClick={() => {
                        player.stopAside(episode.id);
                        void act(
                          () => deletePodcastEpisode(episode.id),
                          () => "podcasts.mutationError",
                        );
                      }}
                    >
                      {t("common.delete")}
                    </button>
                  ) : null}
                </span>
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
