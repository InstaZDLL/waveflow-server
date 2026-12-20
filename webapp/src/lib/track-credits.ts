/**
 * A track's credits as Properties lists them: one row a role, the people in
 * it in the order the server gave them.
 *
 * Two sources, never merged: what the file's tags credit, which are artists
 * of the library, and what MusicBrainz credits on the recording the track was
 * matched with (RFC-032), which are names and nothing more. The same person
 * may be in both, spelled differently, and saying which source said what is
 * the point of showing them apart.
 */

/** One person in a role, with the instrument or vocal part when there is one. */
export type CreditedName = { name: string; detail: string | null };

/** One role and who holds it. */
export type CreditGroup = { role: string; people: CreditedName[] };

/** A credit the file's tags give: `contributors` of the track's answer. */
export type FileCredit = {
  role: string;
  sub_role: string | null;
  artist: { name: string };
};

/** A credit MusicBrainz gives: `musicbrainz_credits` of the track's answer. */
export type MusicBrainzCredit = {
  role: string;
  name: string;
  detail: string | null;
};

/** The roles this client names. One it does not know is shown as it came. */
export const CREDIT_ROLES = [
  "composer",
  "lyricist",
  "writer",
  "arranger",
  "orchestrator",
  "conductor",
  "producer",
  "engineer",
  "mixer",
  "mix",
  "remixer",
  "djmixer",
  "director",
  "performer",
  "vocal",
  "instrument",
] as const;

function grouped(
  credits: { role: string; name: string; detail: string | null }[],
): CreditGroup[] {
  const groups: CreditGroup[] = [];
  for (const credit of credits) {
    const person = { name: credit.name, detail: credit.detail || null };
    const group = groups.find((known) => known.role === credit.role);
    if (!group) {
      groups.push({ role: credit.role, people: [person] });
    } else if (
      // Said twice of one role, it is said once.
      !group.people.some(
        (known) => known.name === person.name && known.detail === person.detail,
      )
    ) {
      group.people.push(person);
    }
  }
  return groups;
}

/** The file's credits, a role after another in the order they first come. */
export function fileCreditGroups(
  credits: FileCredit[] | null | undefined,
): CreditGroup[] {
  return grouped(
    (credits ?? []).map((credit) => ({
      role: credit.role,
      name: credit.artist.name,
      detail: credit.sub_role,
    })),
  );
}

/** MusicBrainz's credits, likewise. */
export function musicBrainzCreditGroups(
  credits: MusicBrainzCredit[] | null | undefined,
): CreditGroup[] {
  return grouped(credits ?? []);
}
