import { formatDuration, type PodcastEpisode } from "../../api";
import { Icon } from "../../components/layout/icons";
import { listening } from "../../lib/aside";
import {
  downloadStanding,
  episodeErrorSentence,
  formatBytes,
  formatShare,
} from "../../lib/podcast-downloads";
import { useAsideProgress } from "../../player/player";
import { type TranslationKey, useI18n } from "../../state/i18n";

/**
 * The line under an episode's title: its date, its length, whether it is
 * here, and how far this account has listened — to the end, or so much left —
 * with a bar for what has a share to show.
 */
export function EpisodeLine({ episode }: { episode: PodcastEpisode }) {
  const { t, locale } = useI18n();
  const standing = downloadStanding(episode);
  const heard = listening(episode);
  const sentence = episode.error ? episodeErrorSentence(episode.error) : null;
  const said: string[] = [];
  if (episode.published_at)
    said.push(new Date(episode.published_at).toLocaleDateString());
  if (episode.duration_ms) said.push(formatDuration(episode.duration_ms));
  if (standing?.kind === "waiting") said.push(t("podcasts.status.waiting"));
  else if (standing)
    said.push(
      t("podcasts.status.downloadingPart", {
        progress:
          standing.kind === "measured"
            ? formatShare(standing.share, locale)
            : formatBytes(standing.received, locale),
      }),
    );
  // "Ready" is what the button beside it says; it is written for an episode
  // not begun, and gives way to how far one has been heard.
  else if (episode.status !== "completed" || heard.kind === "new")
    said.push(
      t(`podcasts.status.${episode.status}` as TranslationKey) +
        (episode.status === "error" && episode.error
          ? ` (${sentence ? t(sentence) : episode.error})`
          : ""),
    );
  if (heard.kind === "started")
    said.push(
      heard.leftMs === null
        ? t("podcasts.resumeAt", { time: formatDuration(heard.positionMs) })
        : t("podcasts.left", { time: formatDuration(heard.leftMs) }),
    );
  // The bar says nothing the line does not: it is left out of what a screen
  // reader announces, which would otherwise read each step of it. A download
  // with no share to show runs without one.
  const bar = standing
    ? { value: standing.kind === "measured" ? standing.share : undefined }
    : heard.kind === "started" && heard.share !== null
      ? { value: heard.share }
      : null;

  return (
    <>
      <span className="muted">
        {said.join(" · ")}
        {heard.kind === "finished" ? (
          <>
            {" · "}
            <span className="episode-finished">
              {t("podcasts.finished")}
              <Icon name="check" size={14} />
            </span>
          </>
        ) : null}
      </span>
      {bar ? (
        <progress
          className="podcast-progress"
          aria-hidden="true"
          max={1}
          value={bar.value}
        />
      ) : null}
    </>
  );
}

/**
 * The same line for the episode in the bar, whose place is the player's: what
 * the page read is as old as the last time it was paused. Apart, so that the
 * tick of playback draws this row and not the list.
 */
export function PlayingEpisodeLine({ episode }: { episode: PodcastEpisode }) {
  const { position, duration } = useAsideProgress();
  const live = {
    ...episode,
    position_ms: Math.round(position * 1000),
    duration_ms: duration ? Math.round(duration * 1000) : episode.duration_ms,
  };
  // Not called finished where that cannot be kept: see `bookmarkWrite`.
  if (!episode.duration_ms && listening(live).kind === "finished")
    return <EpisodeLine episode={{ ...episode, position_ms: null }} />;
  return <EpisodeLine episode={live} />;
}
