import { useMemo } from "react";

import { formatDuration } from "../../api";
import { Artwork } from "../../components/artwork/artwork";
import { ListRoom, useWindowed } from "../../components/catalog/windowed";
import { Icon } from "../../components/layout/icons";
import { EmptyState, PageHeader } from "../../components/layout/page-shell";
import { usePlayer } from "../../player/player";
import { useI18n } from "../../state/i18n";

export function QueuePage() {
  const player = usePlayer();
  const { t } = useI18n();
  const queueKeys = useMemo(() => {
    const occurrences = new Map<string, number>();
    return player.queue.map((song) => {
      const occurrence = occurrences.get(song.id) ?? 0;
      occurrences.set(song.id, occurrence + 1);
      return `${song.id}-${occurrence}`;
    });
  }, [player.queue]);
  // "Play all" on a catalogue queues thousands of tracks.
  const rows = useWindowed<HTMLOListElement>({
    name: "queue-list",
    count: player.queue.length,
    estimate: 68,
    overscan: 8,
  });
  return (
    <section className="queue-page">
      <PageHeader
        kicker={t("nav.group.listen")}
        title={t("nav.queue")}
        detail={t("queue.detail", { count: player.queue.length })}
      >
        {player.queue.length ? (
          <>
            <button
              type="button"
              className="action-primary with-icon"
              onClick={() => player.play(player.queue, 0)}
            >
              <Icon name="play" size={16} filled />
              {t("queue.playStart")}
            </button>
            <button type="button" className="danger" onClick={player.clear}>
              {t("queue.clear")}
            </button>
          </>
        ) : null}
      </PageHeader>
      {player.queue.length ? (
        <ol className="queue-list" ref={rows.list} {...rows.focus}>
          {rows.entries.map((entry) => {
            if (entry.kind === "room") {
              return <ListRoom key={entry.key} height={entry.height} />;
            }
            const position = entry.index;
            const song = player.queue[position];
            return (
              <li
                key={queueKeys[position]}
                className={player.index === position ? "active" : undefined}
                {...rows.item(entry)}
                aria-setsize={rows.windowed ? player.queue.length : undefined}
                aria-posinset={rows.windowed ? position + 1 : undefined}
              >
                <button
                  type="button"
                  className="queue-track"
                  onClick={() => player.play(player.queue, position)}
                >
                  <Artwork
                    artworkId={song.artwork_hash}
                    title={song.title}
                    className="queue-cover"
                  />
                  <span className="queue-copy">
                    <strong className="queue-song-title">{song.title}</strong>
                    <small className="queue-artist muted">
                      {song.artist ?? t("common.unknownArtist")}
                    </small>
                  </span>
                </button>
                <span className="queue-duration muted">
                  {formatDuration(song.duration_ms)}
                </span>
                <button
                  type="button"
                  className="queue-remove"
                  onClick={() => player.remove(position)}
                  aria-label={`${t("queue.remove")}: ${song.title}`}
                >
                  <Icon name="close" size={16} />
                </button>
              </li>
            );
          })}
        </ol>
      ) : (
        <EmptyState icon="queue" message={t("queue.empty")} />
      )}
    </section>
  );
}
