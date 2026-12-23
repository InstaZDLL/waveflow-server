// Maintenance › MusicBrainz › one artist beside the MusicBrainz artist found
// for it, with what tells that one from its namesakes, and what can be
// decided of the pair.

import { Link } from "@tanstack/react-router";

import type { EnrichmentAct, EnrichmentArtist } from "../../../api";
import { Armed } from "../../../components/layout/armed-button";
import {
  artistFacts,
  musicBrainzArtistPage,
} from "../../../lib/musicbrainz-artist";
import { useI18n } from "../../../state/i18n";
import { artistActs } from "./artist-text";

export function ArtistRow({
  artist,
  mayAsk,
  busy,
  onDecide,
}: {
  artist: EnrichmentArtist;
  /** Whether MusicBrainz may be asked about this library now. */
  mayAsk: boolean;
  busy: boolean;
  onDecide: (act: EnrichmentAct) => void;
}) {
  const { t, locale } = useI18n();
  const candidate = artist.candidate;
  const acts = artistActs(artist, mayAsk);
  const percent = new Intl.NumberFormat(locale, {
    style: "percent",
    maximumFractionDigits: 0,
  });
  const facts = candidate ? artistFacts(candidate) : [];
  // Where the candidate comes from, the surest first: a search by name is
  // the one to read twice.
  const evidence = [
    artist.named_by_files ? t("mb.namedByFiles") : null,
    artist.album_evidence > 0
      ? t("mb.artists.evidence", { count: artist.album_evidence })
      : null,
    !artist.named_by_files && artist.album_evidence === 0
      ? t("mb.artists.byName")
      : null,
    artist.score === null || artist.named_by_files || artist.album_evidence > 0
      ? null
      : t("mb.score", { score: percent.format(artist.score) }),
  ].filter((fact): fact is string => fact !== null);

  return (
    <li className="match-row">
      <div className="match-side">
        <div>
          <Link to="/artists/$artistId" params={{ artistId: artist.artist_id }}>
            <strong>{artist.name}</strong>
          </Link>
        </div>
      </div>
      <div className="match-release">
        {candidate ? (
          <>
            <a
              href={musicBrainzArtistPage(candidate.id)}
              target="_blank"
              rel="noopener noreferrer"
              aria-label={t("mb.artists.open", { name: candidate.name })}
            >
              {candidate.name}
            </a>
            {facts.length ? <small>{facts.join(" · ")}</small> : null}
            {candidate.genres.length ? (
              <small className="muted">{candidate.genres.join(" · ")}</small>
            ) : null}
            <small className="muted">{evidence.join(" · ")}</small>
          </>
        ) : (
          <span className="muted">{t("mb.nothingFound")}</span>
        )}
      </div>
      <div className="actions">
        {acts.includes("accept") ? (
          <button
            type="button"
            disabled={busy}
            onClick={() => onDecide("accept")}
            aria-label={`${t("mb.accept")}: ${artist.name}`}
          >
            {t("mb.accept")}
          </button>
        ) : null}
        {acts.includes("reject") ? (
          <button
            type="button"
            disabled={busy}
            onClick={() => onDecide("reject")}
            aria-label={`${t("mb.reject")}: ${artist.name}`}
          >
            {t("mb.reject")}
          </button>
        ) : null}
        {acts.includes("undo") ? (
          <Armed
            // Armed for this candidate: another one starts unarmed.
            key={candidate?.id}
            label="mb.undo"
            title={artist.name}
            busy={busy}
            onConfirm={() => onDecide("undo")}
          />
        ) : null}
        {acts.includes("retry") ? (
          <button
            type="button"
            disabled={busy}
            onClick={() => onDecide("retry")}
            aria-label={`${t("mb.retry")}: ${artist.name}`}
          >
            {t("mb.retry")}
          </button>
        ) : null}
      </div>
    </li>
  );
}
