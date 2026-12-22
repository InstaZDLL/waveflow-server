// What MusicBrainz says of an artist, put in the few words that tell it from
// its namesakes: on the review page, and on the page of an accepted artist.

import type { MusicBrainzArtist } from "../api";

/** The year of a MusicBrainz date, which may be a year, a month or a day. */
function year(date: string | null): string | null {
  const found = date?.match(/^\d{4}/);
  return found ? found[0] : null;
}

/**
 * The years an artist was active, or born and died: `1987–1994`, `1987–` for
 * one that goes on, and nothing when MusicBrainz does not say when it began.
 */
export function lifeSpan(artist: MusicBrainzArtist): string | null {
  const began = year(artist.begin_date);
  if (!began) return null;
  return `${began}–${year(artist.end_date) ?? ""}`;
}

/**
 * Where an artist is from: the area, which is the more precise, and failing
 * that the country. MusicBrainz's own codes for a continent or the world are
 * not a country anyone would read as one.
 */
export function artistPlace(artist: MusicBrainzArtist): string | null {
  if (artist.area) return artist.area;
  const code = artist.country;
  return code?.startsWith("X") && code !== "XK" ? null : code;
}

/** What tells this artist from another of the same name, most telling first. */
export function artistFacts(artist: MusicBrainzArtist): string[] {
  return [
    artist.disambiguation,
    artist.kind,
    artistPlace(artist),
    lifeSpan(artist),
  ].filter((fact): fact is string => Boolean(fact));
}

export function musicBrainzArtistPage(id: string): string {
  return `https://musicbrainz.org/artist/${encodeURIComponent(id)}`;
}
