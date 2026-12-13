// The records a member can ask for, made from what MusicBrainz lists: its
// editions gathered into the records they are editions of, less the ones the
// library already has. No React here, so it is tested without drawing.

import type { CatalogueRelease, MemberRequest } from "../api";

/** A record: a MusicBrainz release group, as one of its editions tells it. */
export type CatalogueRecord = {
  /** The release group: what a request names. */
  releaseGroup: string;
  title: string;
  artist: string;
  /** The year it first came out, when MusicBrainz says. */
  year: string | null;
  /** `Album`, `Single`, `EP` and what qualifies it, as MusicBrainz says. */
  kinds: string[];
};

/**
 * One record for each release group, in the order MusicBrainz first listed
 * an edition of it. A request names the group and never an edition, so
 * twelve pressings of one album are one thing to ask for.
 */
export function recordsOf(releases: CatalogueRelease[]): CatalogueRecord[] {
  const records = new Map<string, CatalogueRecord>();
  for (const release of releases) {
    const group = release.release_group;
    // A record nobody is credited for cannot be asked for: a request names
    // its artist, and the server takes no empty one.
    if (records.has(group.release_group_mbid) || !release.artist.trim()) {
      continue;
    }
    records.set(group.release_group_mbid, {
      releaseGroup: group.release_group_mbid,
      title: group.title || release.title,
      artist: release.artist,
      year: group.first_release_date?.slice(0, 4) || null,
      kinds: [group.primary_type, ...group.secondary_types].filter(
        (kind): kind is string => Boolean(kind),
      ),
    });
  }
  return [...records.values()];
}

/**
 * Case, accents and punctuation do not make two album titles different. The
 * accents set aside are the ones on Latin letters; a mark on a letter of
 * another script stays in its word, where it tells one letter or syllable
 * from another, as in Cyrillic or kana.
 */
function normalize(value: string | null | undefined): string {
  return (value ?? "")
    .toLowerCase()
    .normalize("NFD")
    .replace(/(\p{Script=Latin})[\u0300-\u036f]+/gu, "$1")
    .replace(/[^\p{L}\p{N}\p{M}]+/gu, " ")
    .trim();
}

/**
 * Whether a record MusicBrainz lists is already one of the library's albums,
 * or the album a found track belongs to. The names come from tags and from
 * MusicBrainz, so punctuation and credit order differ: the normalized title
 * has to match, and one artist credit has to contain the other, whole words
 * of it, so that "Queen" is not found in "Queens of the Stone Age" nor "M"
 * in every name with that letter.
 *
 * Names are not identifiers: two records of one title by one artist read as
 * the same here, and the screen lets what was set aside be listed anyway.
 */
export function sameRecord(
  title: string | null | undefined,
  artist: string | null | undefined,
  record: Pick<CatalogueRecord, "title" | "artist">,
): boolean {
  const localTitle = normalize(title);
  const localArtist = normalize(artist);
  const wantedTitle = normalize(record.title);
  const wantedArtist = normalize(record.artist);
  if (!localTitle || !localArtist || !wantedTitle || !wantedArtist) {
    return false;
  }
  if (localTitle !== wantedTitle) return false;
  // Normalized, words are a space apart: padded, one credit is in the other
  // only as whole words.
  const local = ` ${localArtist} `;
  const wanted = ` ${wantedArtist} `;
  return local.includes(wanted) || wanted.includes(local);
}

/** How much of a needle the server's search reads. */
const NEEDLE_MAX = 256;

/**
 * A needle as the library's search can be asked it: its words that hold a
 * letter or a digit. The index is made of those and the server asks for
 * every word it is sent, so one made of signs alone, the "&" of "Simon &
 * Garfunkel", is in no row and takes the whole answer with it. Cut first
 * to what the server reads, which would otherwise cut it after this and
 * could leave the opening sign of a word as the last one. Empty when no
 * word is left: such a needle finds nothing, and is not to be sent.
 */
export function indexedWords(needle: string): string {
  return needle
    .slice(0, NEEDLE_MAX)
    .split(/\s+/u)
    .filter((word) => /[\p{L}\p{N}]/u.test(word))
    .join(" ");
}

/** What the library found, as far as telling a record apart needs it. */
export type LibraryFinds = {
  albums: { title: string; artist: string | null }[];
  songs: { album: string | null; artist: string | null }[];
};

/** The records the library's own answer to the search does not hold. */
export function missingRecords(
  records: CatalogueRecord[],
  found: LibraryFinds,
): CatalogueRecord[] {
  return records.filter(
    (record) =>
      !found.albums.some((album) =>
        sameRecord(album.title, album.artist, record),
      ) &&
      !found.songs.some((song) => sameRecord(song.album, song.artist, record)),
  );
}

/** The states a job is in before it ends. */
const LIVE = new Set([
  "pending",
  "queued",
  "claimed",
  "delivering",
  "publishing",
]);

/** Whether the job a request follows has still to end. */
export function requestIsLive(request: MemberRequest): boolean {
  return request.withdrawn_at === null && LIVE.has(request.job.state);
}

/**
 * One list from two readings of the member's requests, each request once:
 * as `fresh` has it where both do, since that reading is taken every few
 * seconds and the other every minute.
 */
export function mergedRequests(
  older: MemberRequest[],
  fresh: MemberRequest[],
): MemberRequest[] {
  const byId = new Map<string, MemberRequest>();
  for (const request of older) byId.set(request.id, request);
  for (const request of fresh) byId.set(request.id, request);
  return [...byId.values()];
}

/**
 * The request the member has standing for each record of one library, by
 * release group: the one that is still under way if there is one, or else
 * the latest, so a card says "refused" until the record is asked for again.
 * Withdrawn requests say nothing: the record can be asked for anew.
 */
export function requestsByRecord(
  requests: MemberRequest[],
  libraryId: string,
): Map<string, MemberRequest> {
  const byRecord = new Map<string, MemberRequest>();
  for (const request of requests) {
    const group = request.release_group_mbid;
    if (
      !group ||
      request.library_id !== libraryId ||
      request.withdrawn_at !== null
    ) {
      continue;
    }
    const seen = byRecord.get(group);
    if (
      !seen ||
      (requestIsLive(request) && !requestIsLive(seen)) ||
      (requestIsLive(request) === requestIsLive(seen) &&
        request.created_at > seen.created_at)
    ) {
      byRecord.set(group, request);
    }
  }
  return byRecord;
}
