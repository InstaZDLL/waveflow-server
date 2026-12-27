import type { ReactNode } from "react";

import type { TrackVersion } from "../../api";
import { type Locale, useI18n } from "../../state/i18n";
import { containerName, formatNumber, kilohertz } from "./file-quality";
import { VERDICT_LABEL } from "./quality-section";

/**
 * What tells one version from another, in one line: the container, then the
 * numbers the file reports, each with its unit. A number the file does not
 * report is left out rather than written as zero.
 */
export function versionFacts(
  version: TrackVersion,
  locale: Locale,
  t: ReturnType<typeof useI18n>["t"],
): string {
  const facts: string[] = [];
  const container = containerName(version);
  if (container) facts.push(container);
  if (typeof version.sample_rate === "number") {
    facts.push(
      t("properties.khz", { value: kilohertz(version.sample_rate, locale) }),
    );
  }
  if (typeof version.bit_depth === "number") {
    facts.push(t("properties.bits", { value: version.bit_depth }));
  }
  if (typeof version.bitrate === "number") {
    facts.push(
      t("properties.kbps", { value: formatNumber(version.bitrate, locale, 0) }),
    );
  }
  return facts.join(" · ");
}

/**
 * The versions of one track (RFC-036 decision 6), the one that stands for
 * the group marked as such.
 *
 * Shared by a track's Properties and by the duplicates page: the same rows,
 * and whatever each screen may do with one, given as `actions`.
 */
export function VersionList({
  versions,
  actions,
}: {
  versions: TrackVersion[];
  /** What this screen offers for one version, or nothing. */
  actions?: (version: TrackVersion) => ReactNode;
}) {
  const { t, locale } = useI18n();
  return (
    <ul className="list resource-list version-list">
      {versions.map((version) => (
        <li key={version.id}>
          <div className="version-text">
            <strong>{versionFacts(version, locale, t)}</strong>
            <small className="muted version-path">
              {version.relative_path}
            </small>
            <small className="muted version-marks">
              {[
                // The one every listing shows.
                version.version_of == null ? t("versions.standing") : null,
                version.pinned ? t("versions.pinned") : null,
                t(version.received ? "versions.received" : "versions.filed"),
                // What its audio was measured to be (RFC-016), which two
                // files of one format do not share: it ranks the versions.
                // A verdict this client has no name for says nothing.
                VERDICT_LABEL[version.quality?.verdict]
                  ? t(VERDICT_LABEL[version.quality.verdict])
                  : null,
              ]
                .filter(Boolean)
                .join(" · ")}
            </small>
          </div>
          {actions ? (
            <div className="actions version-actions">{actions(version)}</div>
          ) : null}
        </li>
      ))}
    </ul>
  );
}
