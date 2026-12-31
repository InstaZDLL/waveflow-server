// Manage › Activity: what the server is doing now, who is listening and how
// much it is transcoding.

import { useQuery } from "@tanstack/react-query";
import { nowPlayingQuery, transcodeStatusQuery } from "../../../api/queries";
import { PageHeader } from "../../../components/layout/page-shell";
import { type TranscodeLoad, transcodeLoad } from "../../../lib/transcoding";
import { type TranslationKey, useI18n } from "../../../state/i18n";

export function ActivityPage() {
  const { t } = useI18n();
  return (
    <section className="admin-page">
      <PageHeader
        kicker={t("nav.group.server")}
        title={t("nav.activity")}
        detail={t("manage.activityDetail")}
      />
      <div className="admin-grid">
        <NowPlayingPanel />
        <TranscodingPanel />
      </div>
    </section>
  );
}

/** Who is listening to what, right now, across the accounts one can see. */
function NowPlayingPanel() {
  const { t } = useI18n();
  // No stream exists for this one, so it is polled, on the interval the query
  // carries. A query keeps the reading it has while it refetches, so the panel
  // no longer has to hold the previous one in a state of its own to avoid
  // flashing "nobody is listening" every thirty seconds.
  const { data: entries } = useQuery(nowPlayingQuery());

  return (
    <article className="admin-panel now-playing-panel">
      <h3>{t("admin.nowPlaying")}</h3>
      {entries?.length ? (
        <ul className="list resource-list">
          {entries.map((entry) => (
            <li key={`${entry.username}-${entry.song.id}`}>
              <div>
                <strong>{entry.song.title}</strong>
                <small className="muted">
                  {entry.song.artist ?? t("common.unknownArtist")}
                </small>
              </div>
              <span className="muted">{entry.username}</span>
            </li>
          ))}
        </ul>
      ) : (
        <p className="muted">{t("admin.nobodyListening")}</p>
      )}
    </article>
  );
}

/** The word for each load, and the colour the scrobbling rows give a health. */
export const LOAD_BADGE: Record<
  TranscodeLoad,
  { label: TranslationKey; tone: string }
> = {
  open: { label: "admin.transcodingOpen", tone: "health-healthy" },
  full: { label: "admin.transcodingFull", tone: "health-degraded" },
  unavailable: {
    label: "admin.transcodingUnavailable",
    tone: "health-broken",
  },
};

/**
 * Whether the server can transcode, and how much of its room for it is taken
 * (`GET /transcode/status`).
 *
 * Polled on the interval the query carries, like the panel above it. Until a
 * first reading arrives a failure says so, rather than leaving the panel on a
 * wait that is not coming; after one, a failed poll keeps the last reading.
 */
function TranscodingPanel() {
  const { t } = useI18n();
  const { data: status, error } = useQuery(transcodeStatusQuery());

  if (!status) {
    return (
      <article className="admin-panel transcoding-panel">
        <h3>{t("admin.transcoding")}</h3>
        {error ? (
          <p className="error" role="alert">
            {t("admin.transcodingError")}
          </p>
        ) : (
          <p className="muted">{t("common.loading")}</p>
        )}
      </article>
    );
  }

  const load = transcodeLoad(status);
  const badge = LOAD_BADGE[load];
  return (
    <article className="admin-panel transcoding-panel">
      <h3>{t("admin.transcoding")}</h3>
      <span className={`badge ${badge.tone}`}>{t(badge.label)}</span>
      {load === "unavailable" ? (
        <p className="muted">{t("admin.transcodingOriginals")}</p>
      ) : (
        <>
          {load === "full" ? (
            <p className="muted">{t("admin.transcodingRefused")}</p>
          ) : null}
          <dl className="property-list">
            <div className="property-row">
              <dt>{t("admin.transcodingActive")}</dt>
              <dd>
                {t("admin.transcodingCount", {
                  active: status.active,
                  limit: status.global_limit,
                })}
                <meter
                  min={0}
                  max={status.global_limit}
                  value={status.active}
                  aria-label={t("admin.transcodingActive")}
                />
              </dd>
            </div>
            <div className="property-row">
              <dt>{t("admin.transcodingPerAccount")}</dt>
              <dd>
                {t("admin.transcodingPerAccountLimit", {
                  count: status.per_user_limit,
                })}
              </dd>
            </div>
            <div className="property-row">
              <dt>{t("admin.transcodingFormats")}</dt>
              <dd>{status.formats.join(" · ")}</dd>
            </div>
          </dl>
        </>
      )}
    </article>
  );
}
