import {
  useInfiniteQuery,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";

import {
  acceptConfidentAlbums,
  decideEnrichmentAlbum,
  ENRICHMENT_STATES,
  type EnrichmentArtistState,
  type EnrichmentState,
  type EnrichmentStatus,
  runEnrichment,
  setEnrichment,
} from "../../../api";
import {
  enrichmentAlbumsQuery,
  enrichmentStatusQuery,
} from "../../../api/queries";
import { Loading, PageHeader } from "../../../components/layout/page-shell";
import { type TranslationKey, useI18n } from "../../../state/i18n";
import {
  mayCorrectTracks,
  useLibraryScope,
} from "../../../state/library-scope";
import { AlbumRow } from "./album-row";
import { refusal, STATE_LABEL } from "./album-text";
import { ArtistReview } from "./artists";
import { readMore } from "./more";

export { isEnrichmentArtistState } from "./artists";

/** What the page shows the decisions of: the albums, or the artists. */
export type Reviewed =
  | { of: "albums"; state: EnrichmentState }
  | { of: "artists"; state: EnrichmentArtistState };

/** How often the counts are asked again while the server compares albums. */
const REFRESH_MS = 5_000;

/** And while it does not: a scan that ends starts a pass on its own. */
const IDLE_REFRESH_MS = 30_000;

/** How long "Accept all" waits for its second click. */
const CONFIRM_MS = 4_000;

export function isEnrichmentState(value: unknown): value is EnrichmentState {
  return ENRICHMENT_STATES.includes(value as EnrichmentState);
}

/**
 * "MusicBrainz" (RFC-032 decision 11): what the server found for the albums
 * of this library, each beside its release, for its owners and managers to
 * accept, refuse or take back.
 *
 * It opens on what is sure, which is what can be accepted at a glance, all of
 * it at once if the reader is satisfied with what they see. The artists are a
 * list of their own beside the albums' (decision 5).
 */
export function MusicBrainzPage({ shown }: { shown: Reviewed }) {
  const { t } = useI18n();
  const { active, ready } = useLibraryScope();
  const may = mayCorrectTracks(active ?? undefined);
  const header = (
    <PageHeader
      kicker={t("nav.maintenance")}
      title={t("nav.musicbrainz")}
      detail={t("mb.detail")}
    />
  );
  if (!active || !may) {
    return (
      <section>
        {header}
        {ready ? (
          <p className="muted">
            {t(active ? "mb.notYours" : "folders.noLibrary")}
          </p>
        ) : null}
      </section>
    );
  }
  return (
    // Keyed by the library: an error shown belongs to the one it was about.
    <section className="musicbrainz-page" key={active.id}>
      {header}
      <Review libraryId={active.id} shown={shown} />
    </section>
  );
}

function Review({ libraryId, shown }: { libraryId: string; shown: Reviewed }) {
  const { t, locale } = useI18n();
  const client = useQueryClient();
  const status = useQuery({
    ...enrichmentStatusQuery(libraryId),
    staleTime: 0,
    refetchInterval: (query) =>
      query.state.data?.running || query.state.data?.queued
        ? REFRESH_MS
        : IDLE_REFRESH_MS,
  });
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<TranslationKey | null>(null);

  // The list follows the status, every time it is read and not when the counts
  // move: a pass can change an album and leave them as they were. Not on the
  // first answer, which the list was asked beside.
  const readAt = status.dataUpdatedAt;
  const working = Boolean(status.data?.running || status.data?.queued);
  const lastRead = useRef(0);
  useEffect(() => {
    const previous = lastRead.current;
    lastRead.current = readAt;
    if (previous !== 0 && readAt !== previous) {
      // While a pass runs, one under way goes on: many pages take longer to
      // read than the next status to come, and starting over each time would
      // never end. Once it is over the list is read whole.
      for (const list of ["albums", "artists"]) {
        void client.invalidateQueries(
          { queryKey: ["enrichment", libraryId, list] },
          { cancelRefetch: !working },
        );
      }
    }
  }, [readAt, working, libraryId, client]);

  /** Does one thing at a time, says what came of it, and reads again. */
  async function act(
    work: () => Promise<unknown>,
    explain: (cause: unknown) => TranslationKey = refusal,
  ) {
    setBusy(true);
    setProblem(null);
    try {
      await work();
    } catch (cause) {
      setProblem(explain(cause));
    } finally {
      setBusy(false);
      // Whatever was answered: a refusal means the page is out of date. Every
      // query, since an accepted match shows wherever genres and dates do.
      void client.invalidateQueries();
    }
  }

  if (!status.data) return <Loading error={status.error} />;
  const now = status.data;
  const number = new Intl.NumberFormat(locale);
  const willFill = ["genres", "dates", "covers", "credits"].some((field) =>
    now.fields.includes(field),
  );

  return (
    <>
      <div className="match-switch">
        <label>
          <input
            type="checkbox"
            checked={now.enabled}
            // Taking the library out is never refused.
            disabled={busy || (!now.available && !now.enabled)}
            onChange={(event) => {
              const enabled = event.target.checked;
              void act(() => setEnrichment(libraryId, enabled));
            }}
          />
          <span>{t("mb.enrol")}</span>
        </label>
        <p className="muted">
          {t(now.available ? "mb.enrolDetail" : "mb.unavailable")}
        </p>
      </div>
      {problem ? (
        <p className="error" role="alert">
          {t(problem)}
        </p>
      ) : null}
      {now.available && now.enabled ? (
        <PassStatus
          status={now}
          busy={busy}
          onRun={() => void act(() => runEnrichment(libraryId))}
        />
      ) : null}
      {willFill ? null : <p className="muted">{t("mb.fillsNothing")}</p>}
      {now.fields.includes("covers") ? (
        <p className="muted">{t("mb.givesCovers")}</p>
      ) : null}
      {now.fields.includes("credits") ? (
        <p className="muted">{t("mb.givesCredits")}</p>
      ) : null}
      {now.auto_apply ? <p className="muted">{t("mb.autoApply")}</p> : null}
      {now.artists ? (
        <ul className="quality-verdicts" aria-label={t("mb.kinds")}>
          <li>
            <Link
              to="/maintenance/musicbrainz"
              search={{}}
              className="attention-category"
              aria-current={shown.of === "albums" ? "page" : undefined}
            >
              <span>{t("mb.kind.albums")}</span>
              <small className="attention-count">
                {number.format(now.albums.total)}
              </small>
            </Link>
          </li>
          <li>
            <Link
              to="/maintenance/musicbrainz"
              search={{ of: "artists" }}
              className="attention-category"
              aria-current={shown.of === "artists" ? "page" : undefined}
            >
              <span>{t("mb.kind.artists")}</span>
              <small className="attention-count">
                {number.format(now.artists.total)}
              </small>
            </Link>
          </li>
        </ul>
      ) : null}
      {shown.of === "artists" && now.artists ? (
        <ArtistReview
          libraryId={libraryId}
          state={shown.state}
          counts={now.artists}
          mayAsk={now.available && now.enabled}
          busy={busy}
          act={act}
        />
      ) : (
        <AlbumReview
          libraryId={libraryId}
          state={shown.of === "albums" ? shown.state : "confident"}
          status={now}
          busy={busy}
          act={act}
        />
      )}
    </>
  );
}

/** The albums: the lists by state, and all the sure ones at once. */
function AlbumReview({
  libraryId,
  state,
  status: now,
  busy,
  act,
}: {
  libraryId: string;
  state: EnrichmentState;
  status: EnrichmentStatus;
  busy: boolean;
  act: (work: () => Promise<unknown>) => Promise<void>;
}) {
  const { t, locale } = useI18n();
  const number = new Intl.NumberFormat(locale);
  return (
    <>
      <ul className="quality-verdicts" aria-label={t("mb.filters")}>
        {ENRICHMENT_STATES.map((key) => (
          <li key={key}>
            <Link
              to="/maintenance/musicbrainz"
              search={{ state: key }}
              className={`attention-category${now.albums[key] === 0 ? " empty" : ""}`}
              aria-current={state === key ? "page" : undefined}
            >
              <span>{t(STATE_LABEL[key])}</span>
              <small className="attention-count">
                {number.format(now.albums[key])}
              </small>
            </Link>
          </li>
        ))}
      </ul>
      {state === "confident" && now.available && now.enabled ? (
        <AcceptAll
          count={now.albums.confident - now.albums.accepting}
          busy={busy}
          asOf={now.albums.confident_as_of ?? 0}
          onConfirm={(asOf) =>
            void act(() => acceptConfidentAlbums(libraryId, asOf))
          }
        />
      ) : null}
      <AlbumList
        // One list per state: a read asked of this one is not finished on
        // another once the filter has moved.
        key={state}
        libraryId={libraryId}
        state={state}
        fields={now.fields}
        mayAsk={now.available && now.enabled}
        busy={busy}
        act={act}
      />
    </>
  );
}

/** Where the comparison stands, in one line, and the button that asks for it. */
function PassStatus({
  status,
  busy,
  onRun,
}: {
  status: EnrichmentStatus;
  busy: boolean;
  onRun: () => void;
}) {
  const { t, locale } = useI18n();
  const number = new Intl.NumberFormat(locale);
  const { total, undecided, accepting } = status.albums;
  const text = (() => {
    if (status.running) {
      if (accepting > 0) return t("mb.status.accepting", { count: accepting });
      return t("mb.status.running", {
        done: number.format(total - undecided),
        total: number.format(total),
      });
    }
    if (status.queued) return t("mb.status.asked");
    if (status.unreachable) return t("mb.status.unreachable");
    if (accepting > 0) return t("mb.status.accepting", { count: accepting });
    return undecided > 0
      ? t("mb.status.left", { count: undecided })
      : t("mb.status.done", { count: total });
  })();
  const working = status.running || status.queued;
  return (
    <div className="match-status">
      <p
        className={`quality-status ${working ? "running" : "idle"}`}
        role="status"
        aria-live="polite"
      >
        {working ? (
          <span className="quality-status-dot" aria-hidden="true" />
        ) : null}
        {text}
      </p>
      {working ? null : (
        <button type="button" disabled={busy} onClick={onRun}>
          {t("mb.run")}
        </button>
      )}
    </div>
  );
}

/**
 * Accepts every sure album of the library, not only the ones drawn: the first
 * click says how many, and the second, within four seconds, does it. What the
 * first one said is what is accepted, whatever the pass finds in between.
 */
function AcceptAll({
  count,
  asOf,
  busy,
  onConfirm,
}: {
  count: number;
  asOf: number;
  busy: boolean;
  onConfirm: (asOf: number) => void;
}) {
  const { t } = useI18n();
  const [armed, setArmed] = useState<{ count: number; asOf: number } | null>(
    null,
  );
  useEffect(() => {
    if (!armed) return;
    const timer = window.setTimeout(() => setArmed(null), CONFIRM_MS);
    return () => window.clearTimeout(timer);
  }, [armed]);
  if (count <= 0) return null;
  return (
    <div className="section-actions">
      <button
        type="button"
        className={armed ? "action-primary" : undefined}
        disabled={busy}
        onClick={() => {
          setArmed(armed ? null : { count, asOf });
          if (armed) onConfirm(armed.asOf);
        }}
      >
        {armed
          ? t("mb.confirmAcceptAll", { count: armed.count })
          : t("mb.acceptAll")}
      </button>
    </div>
  );
}

function AlbumList({
  libraryId,
  state,
  fields,
  mayAsk,
  busy,
  act,
}: {
  libraryId: string;
  state: EnrichmentState;
  fields: string[];
  mayAsk: boolean;
  busy: boolean;
  act: (work: () => Promise<unknown>) => Promise<void>;
}) {
  const { t } = useI18n();
  const listing = useInfiniteQuery({
    ...enrichmentAlbumsQuery(libraryId, state),
    staleTime: 0,
  });
  if (!listing.data) return <Loading error={listing.error} />;
  // Pages are read one after another under a list that moves: an album can be
  // at the end of one and the start of the next.
  const albums = [
    ...new Map(
      listing.data.pages.flat().map((album) => [album.album_id, album]),
    ).values(),
  ];
  if (!albums.length) return <p className="muted">{t("mb.empty")}</p>;
  return (
    <>
      <ul className="list resource-list match-list">
        {albums.map((album) => (
          <AlbumRow
            key={album.album_id}
            album={album}
            fields={fields}
            mayAsk={mayAsk}
            busy={busy}
            onDecide={(decision) =>
              void act(() =>
                decideEnrichmentAlbum(
                  libraryId,
                  album.album_id,
                  decision,
                  album.release?.id,
                ),
              )
            }
          />
        ))}
      </ul>
      {/* A page that did not come, or pages that could not be read again:
          asking for more then reads them again first, and says so when
          that fails too. */}
      {listing.isFetchNextPageError || listing.isRefetchError ? (
        <p className="error" role="alert">
          {t("common.loadError")}
        </p>
      ) : null}
      {listing.hasNextPage ? (
        <div className="actions list-more">
          <button
            type="button"
            onClick={() => void readMore(listing)}
            disabled={listing.isFetchingNextPage}
          >
            {t("mb.more")}
          </button>
        </div>
      ) : null}
    </>
  );
}
