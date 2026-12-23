// Maintenance › MusicBrainz › the artists (RFC-032 decision 5). Nothing is
// ever accepted for an artist without someone looking: two bands share a
// name, and what is shown is what tells the candidate from its namesakes.

import { useInfiniteQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useEffect, useState } from "react";

import {
  acceptCreditedArtists,
  decideEnrichmentArtist,
  ENRICHMENT_ARTIST_STATES,
  type EnrichmentArtistCounts,
  type EnrichmentArtistState,
} from "../../../api";
import { enrichmentArtistsQuery } from "../../../api/queries";
import { Loading } from "../../../components/layout/page-shell";
import { type TranslationKey, useI18n } from "../../../state/i18n";
import { ArtistRow } from "./artist-row";
import { ARTIST_STATE_LABEL, artistRefusal, batchRefusal } from "./artist-text";
import { readMore } from "./more";

/** How long "Accept those your albums vouch for" waits for its second click. */
const CONFIRM_MS = 4_000;

export function isEnrichmentArtistState(
  value: unknown,
): value is EnrichmentArtistState {
  return ENRICHMENT_ARTIST_STATES.includes(value as EnrichmentArtistState);
}

type Act = (
  work: () => Promise<unknown>,
  explain?: (cause: unknown) => TranslationKey,
) => Promise<void>;

export function ArtistReview({
  libraryId,
  state,
  counts,
  mayAsk,
  busy,
  act,
}: {
  libraryId: string;
  state: EnrichmentArtistState;
  counts: EnrichmentArtistCounts;
  mayAsk: boolean;
  busy: boolean;
  act: Act;
}) {
  const { t, locale } = useI18n();
  const number = new Intl.NumberFormat(locale);
  return (
    <>
      <p className="muted">{t("mb.artists.detail")}</p>
      <ul className="quality-verdicts" aria-label={t("mb.filters")}>
        {ENRICHMENT_ARTIST_STATES.map((key) => (
          <li key={key}>
            <Link
              to="/maintenance/musicbrainz"
              search={{ of: "artists", state: key }}
              className={`attention-category${counts[key] === 0 ? " empty" : ""}`}
              aria-current={state === key ? "page" : undefined}
            >
              <span>{t(ARTIST_STATE_LABEL[key])}</span>
              <small className="attention-count">
                {number.format(counts[key])}
              </small>
            </Link>
          </li>
        ))}
      </ul>
      {state === "pending" && mayAsk ? (
        <AcceptCredited
          count={counts.credited}
          token={counts.credited_token ?? ""}
          busy={busy}
          onConfirm={(token) =>
            void act(
              () => acceptCreditedArtists(libraryId, token),
              batchRefusal,
            )
          }
        />
      ) : null}
      <ArtistList
        // One list per state: a read asked of this one is not finished on
        // another once the filter has moved.
        key={state}
        libraryId={libraryId}
        state={state}
        mayAsk={mayAsk}
        busy={busy}
        act={act}
      />
    </>
  );
}

/**
 * Accepts every artist a matched album vouches for, not only the ones drawn:
 * the first click says how many, and the second, within four seconds, does
 * it. The others, found by name alone, are left to be read one by one.
 *
 * What is confirmed is what was read: the server is told which artists were
 * counted and accepts those or nobody, and a count that moves under the
 * confirmation, by its number or by who is in it, takes it back.
 */
function AcceptCredited({
  count,
  token,
  busy,
  onConfirm,
}: {
  count: number;
  token: string;
  busy: boolean;
  onConfirm: (token: string) => void;
}) {
  const { t } = useI18n();
  const [armed, setArmed] = useState<{ count: number; token: string } | null>(
    null,
  );
  useEffect(() => {
    if (armed === null) return;
    const timer = window.setTimeout(() => setArmed(null), CONFIRM_MS);
    return () => window.clearTimeout(timer);
  }, [armed]);
  // Armed for this count and no other, and for good: a number that comes
  // back to what it was names other artists, and is asked for again.
  const confirming =
    armed !== null && armed.count === count && armed.token === token;
  useEffect(() => {
    if (armed !== null && !confirming) setArmed(null);
  }, [armed, confirming]);
  if (count <= 0) return null;
  return (
    <div className="section-actions">
      <button
        type="button"
        className={confirming ? "action-primary" : undefined}
        disabled={busy}
        onClick={() => {
          setArmed(confirming ? null : { count, token });
          if (confirming) onConfirm(token);
        }}
      >
        {confirming
          ? t("mb.artists.confirmAcceptCredited", { count })
          : t("mb.artists.acceptCredited")}
      </button>
    </div>
  );
}

function ArtistList({
  libraryId,
  state,
  mayAsk,
  busy,
  act,
}: {
  libraryId: string;
  state: EnrichmentArtistState;
  mayAsk: boolean;
  busy: boolean;
  act: Act;
}) {
  const { t } = useI18n();
  const listing = useInfiniteQuery({
    ...enrichmentArtistsQuery(libraryId, state),
    staleTime: 0,
  });
  if (!listing.data) return <Loading error={listing.error} />;
  // Pages are read one after another under a list that moves: an artist can
  // be at the end of one and the start of the next.
  const artists = [
    ...new Map(
      listing.data.pages.flat().map((artist) => [artist.artist_id, artist]),
    ).values(),
  ];
  if (!artists.length) return <p className="muted">{t("mb.artists.empty")}</p>;
  return (
    <>
      <ul className="list resource-list match-list">
        {artists.map((artist) => (
          <ArtistRow
            key={artist.artist_id}
            artist={artist}
            mayAsk={mayAsk}
            busy={busy}
            onDecide={(decision) =>
              void act(
                () =>
                  decideEnrichmentArtist(
                    libraryId,
                    artist.artist_id,
                    decision,
                    {
                      state: artist.state,
                      musicbrainzId: artist.candidate?.id,
                      updatedAt: artist.updated_at,
                    },
                  ),
                artistRefusal,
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
            {t("mb.artists.more")}
          </button>
        </div>
      ) : null}
    </>
  );
}
