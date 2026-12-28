import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";

import {
  pinTrackVersion,
  type Song,
  type TrackVersion,
  unpinTrackVersion,
} from "../../api";
import { trackVersionsQuery, versionsMoved } from "../../api/queries";
import { useI18n } from "../../state/i18n";
import { mayCorrectTracks, useLibraryScope } from "../../state/library-scope";
import { useVersionFocus, VersionList } from "./version-list";

/**
 * The other files of the same recording (RFC-036 decision 6), for a track
 * that has any, with the pin for the library's owners and managers.
 *
 * Asked for only when the track says it has versions: a track alone shows
 * no section, and costs no request.
 */
export function VersionsSection({ song }: { song: Song }) {
  const { t } = useI18n();
  const { libraries } = useLibraryScope();
  const client = useQueryClient();
  const several = (song.version_count ?? 1) > 1;
  const { data, error } = useQuery({
    ...trackVersionsQuery(song.id),
    enabled: several,
  });
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const focus = useVersionFocus();
  if (!several) return null;
  const may = mayCorrectTracks(
    libraries.find((library) => library.id === song.library_id),
  );

  async function pin(version: TrackVersion) {
    focus.keep(version.id);
    setBusy(true);
    setFailed(false);
    try {
      await (version.pinned ? unpinTrackVersion : pinTrackVersion)(version.id);
      // Which version stands changed: every listing that showed one of them
      // is stale, wherever it was drawn.
      await client.invalidateQueries(versionsMoved);
    } catch {
      setFailed(true);
      // A refusal says the list is out of date: the version went meanwhile.
      await client.invalidateQueries(versionsMoved);
    } finally {
      setBusy(false);
    }
  }

  return (
    <section ref={focus.within}>
      <h3>{t("versions.title")}</h3>
      <p className="muted">{t("versions.note")}</p>
      {failed ? (
        <p className="error" role="alert">
          {t("versions.pinFailed")}
        </p>
      ) : null}
      {error ? (
        <p className="error" role="alert">
          {t("versions.loadError")}
        </p>
      ) : data ? (
        <VersionList
          versions={data}
          actions={
            may
              ? (version) => (
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => void pin(version)}
                    aria-label={`${t(version.pinned ? "versions.unpin" : "versions.pin")}: ${version.relative_path}`}
                  >
                    {t(version.pinned ? "versions.unpin" : "versions.pin")}
                  </button>
                )
              : undefined
          }
        />
      ) : null}
    </section>
  );
}
