// The controls the bar and the sheet over the page both show: the line, the
// transport and the level. One set, so that the two cannot come to disagree.
import { type CSSProperties, useState } from "react";

import { formatDuration } from "../api";
import { Icon } from "../components/layout/icons";
import type { Aside } from "../lib/aside";
import { useI18n } from "../state/i18n";
import { useAsideProgress, usePlayer, usePlayerProgress } from "./context";

/**
 * The line under the transport: where playback is, and a range to move it.
 * Shared by the queue and an episode, each with its own clock.
 */
function Scrubber({
  position,
  duration,
  onSeek,
}: {
  position: number;
  duration: number;
  onSeek: (seconds: number) => void;
}) {
  const { t } = useI18n();
  const [scrubbing, setScrubbing] = useState<number | null>(null);
  const commit = (value: number) => {
    onSeek(value);
    setScrubbing(null);
  };
  return (
    // `--played` is the share already heard: that part of the line is drawn
    // as the mark's wave and the rest straight, beneath a range input that
    // keeps every interaction.
    <div
      className="player-progress"
      style={
        {
          "--played":
            duration > 0 ? Math.min(1, (scrubbing ?? position) / duration) : 0,
        } as CSSProperties
      }
    >
      <span>{formatDuration((scrubbing ?? position) * 1000)}</span>
      <span className="progress-wave" aria-hidden="true" />
      <input
        type="range"
        min={0}
        max={duration || 0}
        step={0.5}
        value={scrubbing ?? position}
        onChange={(event) => setScrubbing(Number(event.target.value))}
        onMouseUp={(event) => commit(Number(event.currentTarget.value))}
        onTouchEnd={(event) => commit(Number(event.currentTarget.value))}
        onKeyUp={(event) => commit(Number(event.currentTarget.value))}
        aria-label={t("player.seek")}
      />
      <span>{formatDuration(duration * 1000)}</span>
    </div>
  );
}

export function QueueScrubber() {
  const player = usePlayer();
  const progress = usePlayerProgress();
  return (
    <Scrubber
      position={progress.position}
      duration={progress.duration}
      onSeek={player.seek}
    />
  );
}

export function AsideScrubber() {
  const player = usePlayer();
  const progress = useAsideProgress();
  return (
    <Scrubber
      position={progress.position}
      duration={progress.duration}
      onSeek={player.seekAside}
    />
  );
}

/** The level, which is the same for the queue and for an aside. */
export function LevelControls() {
  const player = usePlayer();
  const { t } = useI18n();
  return (
    <>
      <button
        type="button"
        onClick={player.toggleMute}
        aria-label={player.muted ? t("player.unmute") : t("player.mute")}
        aria-pressed={player.muted}
      >
        <Icon name={player.muted ? "muted" : "volume"} size={18} />
      </button>
      <input
        type="range"
        className="volume"
        min={0}
        max={1}
        step={0.01}
        value={player.muted ? 0 : player.volume}
        onChange={(event) => player.setVolume(Number(event.target.value))}
        aria-label={t("player.volume")}
      />
    </>
  );
}

/** The queue's transport: the modes on either side of previous, play, next. */
export function QueueTransport() {
  const player = usePlayer();
  const { t } = useI18n();
  const repeatLabel =
    player.repeat === "off"
      ? t("player.repeatOff")
      : player.repeat === "all"
        ? t("player.repeatAll")
        : t("player.repeatOne");
  return (
    <div className="player-controls">
      <button
        type="button"
        className={player.shuffle ? "mode on" : "mode"}
        onClick={player.toggleShuffle}
        aria-label={t("player.shuffle")}
        aria-pressed={player.shuffle}
      >
        <Icon name="random" size={18} />
      </button>
      <button
        type="button"
        onClick={player.previous}
        aria-label={t("player.previous")}
      >
        <Icon name="previous" />
      </button>
      <button
        type="button"
        className="primary"
        onClick={player.toggle}
        aria-label={player.playing ? t("player.pause") : t("player.play")}
      >
        <Icon name={player.playing ? "pause" : "play"} size={24} filled />
      </button>
      <button type="button" onClick={player.next} aria-label={t("player.next")}>
        <Icon name="next" />
      </button>
      {/* Three states on one button, so its label carries the current one
          rather than the action — a screen reader hearing "repeat" alone
          could not tell which of the three is on. */}
      <button
        type="button"
        className={player.repeat === "off" ? "mode" : "mode on"}
        onClick={player.cycleRepeat}
        aria-label={repeatLabel}
      >
        <Icon
          name={player.repeat === "one" ? "repeatOne" : "repeat"}
          size={18}
        />
      </button>
    </div>
  );
}

/**
 * An aside's transport. A station has nothing to pause, so its button stops
 * it; the second takes the aside out of the player, which leaves the queue's
 * track there, paused where it was.
 */
export function AsideTransport({ aside }: { aside: Aside }) {
  const player = usePlayer();
  const { t } = useI18n();
  const live = aside.kind === "live";
  const primaryLabel = player.asidePlaying
    ? live
      ? t("player.stopLive")
      : t("player.pause")
    : t("player.play");
  return (
    <div className="player-controls">
      <button
        type="button"
        className="primary"
        onClick={player.toggleAside}
        aria-label={primaryLabel}
      >
        <Icon
          name={player.asidePlaying ? (live ? "stop" : "pause") : "play"}
          size={24}
          filled
        />
      </button>
      <button
        type="button"
        onClick={() => player.stopAside()}
        aria-label={t("player.closeAside")}
      >
        <Icon name="close" />
      </button>
    </div>
  );
}
