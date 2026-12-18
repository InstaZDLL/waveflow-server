import {
  CREDIT_ROLES,
  type CreditGroup,
  type FileCredit,
  fileCreditGroups,
  type MusicBrainzCredit,
  musicBrainzCreditGroups,
} from "../../lib/track-credits";
import { type TranslationKey, useI18n } from "../../state/i18n";

/**
 * Who is credited on a track, in its properties: what the file's tags say,
 * then what MusicBrainz says of the recording the track was matched with
 * (RFC-032 decision 11), each under its own heading.
 *
 * The two are never merged. One is the file's, and a retag changes it; the
 * other was given by a match, and undoing the match takes it back. Printed as
 * one list, a name spelled two ways would read as two people, and nobody
 * could tell which of the two a correction would reach.
 */
export function CreditsSection({
  file,
  musicBrainz,
}: {
  file: FileCredit[] | null | undefined;
  musicBrainz: MusicBrainzCredit[] | null | undefined;
}) {
  const { t } = useI18n();
  const fromFile = fileCreditGroups(file);
  const fromMusicBrainz = musicBrainzCreditGroups(musicBrainz);
  if (fromFile.length === 0 && fromMusicBrainz.length === 0) return null;
  return (
    <section>
      <h3>{t("properties.credits")}</h3>
      <CreditList title={t("properties.creditsFile")} groups={fromFile} />
      <CreditList
        title={t("properties.creditsMusicBrainz")}
        groups={fromMusicBrainz}
      />
    </section>
  );
}

function CreditList({
  title,
  groups,
}: {
  title: string;
  groups: CreditGroup[];
}) {
  const { t } = useI18n();
  if (groups.length === 0) return null;
  // A role this client has no name for is shown as the server spelled it,
  // rather than as a key or not at all: the list of roles is MusicBrainz's.
  const label = (role: string) =>
    (CREDIT_ROLES as readonly string[]).includes(role)
      ? t(`credits.role.${role}` as TranslationKey)
      : role;
  return (
    <>
      <h4 className="property-source">{title}</h4>
      <dl className="property-list">
        {groups.map((group) => (
          <div className="property-row" key={group.role}>
            <dt>{label(group.role)}</dt>
            <dd>
              <ul className="property-people">
                {group.people.map((person) => (
                  <li key={`${person.name}\u0000${person.detail ?? ""}`}>
                    {person.name}
                    {person.detail ? (
                      <>
                        {" "}
                        <small className="property-detail">
                          {person.detail}
                        </small>
                      </>
                    ) : null}
                  </li>
                ))}
              </ul>
            </dd>
          </div>
        ))}
      </dl>
    </>
  );
}
