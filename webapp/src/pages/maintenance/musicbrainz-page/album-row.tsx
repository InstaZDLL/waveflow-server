// Maintenance › MusicBrainz › one album beside the release it was matched
// with, and what can be decided of the pair.

import type { EnrichmentAct, EnrichmentAlbum } from "../../../api";
import { Artwork } from "../../../components/artwork/artwork";
import { Armed } from "../../../components/layout/armed-button";
import { useI18n } from "../../../state/i18n";
import {
  actsOn,
  REASON_LABEL,
  releaseCountry,
  releasePage,
  wouldFill,
} from "./album-text";

export function AlbumRow({
  album,
  fields,
  mayAsk,
  busy,
  onDecide,
}: {
  album: EnrichmentAlbum;
  /** The fields the operator lets a match fill. */
  fields: string[];
  /** Whether MusicBrainz may be asked about this library now. */
  mayAsk: boolean;
  busy: boolean;
  onDecide: (act: EnrichmentAct) => void;
}) {
  const { t, locale } = useI18n();
  const release = album.release;
  const acts = actsOn(album, mayAsk);
  const reason = album.pending_reason
    ? REASON_LABEL[album.pending_reason]
    : undefined;
  // Applied to an album whose files left nothing out, a match gave nothing.
  const gave = album.state !== "applied" || album.filled;
  // Of an applied album, the credits its tracks carry; of one that waits,
  // those its release has for them. They are not the same thing: an album
  // applied before credits were kept is given them by a later pass, and a
  // release may be gone by then.
  const credits =
    album.state === "applied"
      ? album.credited
      : Boolean(release?.credited_tracks);
  const fills =
    release && gave
      ? wouldFill(release, fields, credits ? t("mb.credits") : undefined)
      : [];
  const percent = new Intl.NumberFormat(locale, {
    style: "percent",
    maximumFractionDigits: 0,
  });
  const line = (...facts: (string | number | null | undefined)[]) =>
    facts.filter((fact) => fact !== null && fact !== undefined).join(" · ");

  return (
    <li className="match-row">
      <div className="match-side">
        <Artwork
          artworkId={album.artwork_hash}
          title={album.title}
          className="song-cover"
        />
        <div>
          <strong>{album.title}</strong>
          <small className="muted">
            {line(
              album.artist,
              album.year,
              t("mb.tracks", { count: album.track_count }),
            )}
          </small>
        </div>
      </div>
      <div className="match-release">
        {release ? (
          <>
            <a
              href={releasePage(release.id)}
              target="_blank"
              rel="noopener noreferrer"
              aria-label={t("mb.openRelease", {
                title: release.title ?? album.title,
              })}
            >
              {release.title ?? release.id}
            </a>
            <small className="muted">
              {line(
                release.artist,
                release.date,
                releaseCountry(release),
                release.track_count === null
                  ? null
                  : t("mb.tracks", { count: release.track_count }),
              )}
            </small>
            {fills.length ? (
              <small>
                {t(album.state === "applied" ? "mb.gave" : "mb.wouldGive", {
                  facts: fills.join(" · "),
                })}
              </small>
            ) : (
              <small className="muted">{t("mb.givesNothing")}</small>
            )}
            <small className="muted">
              {line(
                t("mb.paired", {
                  paired: album.paired_tracks,
                  count: album.track_count,
                }),
                album.score === null
                  ? null
                  : t("mb.score", { score: percent.format(album.score) }),
                album.named_by_files ? t("mb.namedByFiles") : null,
              )}
            </small>
          </>
        ) : (
          <span className="muted">{t("mb.nothingFound")}</span>
        )}
        {reason ? <small className="match-reason">{t(reason)}</small> : null}
        {album.outdated ? (
          <small className="muted">{t("mb.outdated")}</small>
        ) : null}
      </div>
      <div className="actions">
        {album.accepting ? (
          <span className="badge">{t("mb.accepting")}</span>
        ) : null}
        {acts.includes("accept") ? (
          <button
            type="button"
            disabled={busy}
            onClick={() => onDecide("accept")}
            aria-label={`${t("mb.accept")}: ${album.title}`}
          >
            {t("mb.accept")}
          </button>
        ) : null}
        {acts.includes("reject") ? (
          <button
            type="button"
            disabled={busy}
            onClick={() => onDecide("reject")}
            aria-label={`${t("mb.reject")}: ${album.title}`}
          >
            {t("mb.reject")}
          </button>
        ) : null}
        {acts.includes("undo") ? (
          <Armed
            // Armed for this release: another one starts unarmed.
            key={release?.id}
            label="mb.undo"
            title={album.title}
            busy={busy}
            onConfirm={() => onDecide("undo")}
          />
        ) : null}
        {acts.includes("retry") ? (
          <button
            type="button"
            disabled={busy}
            onClick={() => onDecide("retry")}
            aria-label={`${t("mb.retry")}: ${album.title}`}
          >
            {t("mb.retry")}
          </button>
        ) : null}
      </div>
    </li>
  );
}
