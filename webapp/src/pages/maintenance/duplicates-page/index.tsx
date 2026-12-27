import { useInfiniteQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo, useState } from "react";

import {
  ApiError,
  deleteReceivedFile,
  pinTrackVersion,
  type TrackVersion,
  unpinTrackVersion,
} from "../../../api";
import { duplicatesQuery } from "../../../api/queries";
import { Loading, PageHeader } from "../../../components/layout/page-shell";
import { VersionList } from "../../../components/track/version-list";
import { useI18n } from "../../../state/i18n";
import {
  mayCorrectTracks,
  useLibraryScope,
} from "../../../state/library-scope";
import { RemovalDialog } from "./removal-dialog";

/**
 * "Duplicates" (RFC-036 decision 8): the tracks of a library that have more
 * than one file, for its owners and managers.
 *
 * Each group is one recording and its versions, the one every listing shows
 * first. Two things can be done to a version. Pinning it makes it the one
 * shown, whatever the rules would have chosen. Deleting it is offered only
 * for a file the server received, never for one the operator filed, and only
 * after a dialog has said what goes with it: the server refuses the last
 * version of a track, and so the button is not drawn for a group of one.
 */
export function DuplicatesPage() {
  const { t } = useI18n();
  const { active, ready } = useLibraryScope();
  const libraryId = active?.id ?? "";
  const may = mayCorrectTracks(active ?? undefined);
  const duplicates = useInfiniteQuery({
    ...duplicatesQuery(libraryId),
    enabled: active !== null && may,
    staleTime: 0,
  });
  const client = useQueryClient();
  const groups = useMemo(
    () => duplicates.data?.pages.flatMap((page) => page.groups) ?? [],
    [duplicates.data],
  );
  const total = duplicates.data?.pages[0]?.total;
  const [busy, setBusy] = useState(false);
  const [removing, setRemoving] = useState<TrackVersion | null>(null);
  const [notice, setNotice] = useState<{ error: boolean; text: string } | null>(
    null,
  );

  const header = (
    <PageHeader
      kicker={t("nav.maintenance")}
      title={t("nav.duplicates")}
      detail={
        total === undefined
          ? undefined
          : total === 0
            ? t("duplicates.nothing")
            : t("duplicates.total", { count: total })
      }
    />
  );

  if (ready && (!active || !may)) {
    return (
      <section>
        {header}
        <p className="muted">
          {t(active ? "duplicates.notYours" : "folders.noLibrary")}
        </p>
      </section>
    );
  }

  async function pin(version: TrackVersion) {
    setBusy(true);
    setNotice(null);
    try {
      await (version.pinned ? unpinTrackVersion : pinTrackVersion)(version.id);
      // Which version stands changed, everywhere one of them was listed.
      await client.invalidateQueries();
    } catch {
      setNotice({ error: true, text: t("versions.pinFailed") });
    } finally {
      setBusy(false);
    }
  }

  async function remove(version: TrackVersion) {
    setBusy(true);
    setNotice(null);
    try {
      const outcome = await deleteReceivedFile(version.id);
      setNotice({
        error: false,
        // The track is gone in all three; what differs is the file.
        text: outcome.file_removed
          ? t("duplicates.deleted")
          : outcome.removal_pending
            ? t("duplicates.deletedPending")
            : t("duplicates.deletedLeft"),
      });
      await client.invalidateQueries();
    } catch (error) {
      const status = error instanceof ApiError ? error.status : 0;
      setNotice({
        error: true,
        text:
          status === 409
            ? t("duplicates.refused")
            : status === 503
              ? t("duplicates.unavailable")
              : t("duplicates.failed"),
      });
    } finally {
      setBusy(false);
      setRemoving(null);
    }
  }

  return (
    <section className="duplicates-page">
      {header}
      <p className="muted">{t("duplicates.note")}</p>
      {notice ? (
        <p
          className={notice.error ? "error" : "notice"}
          role={notice.error ? "alert" : "status"}
        >
          {notice.text}
        </p>
      ) : null}
      {!duplicates.data ? (
        <Loading error={duplicates.error} />
      ) : (
        <>
          {groups.map((group) => {
            const standing = group.versions[0];
            if (!standing) return null;
            return (
              <section
                className="duplicate-group"
                key={standing.id}
                aria-label={standing.title}
              >
                <header>
                  <h3>{standing.title}</h3>
                  <small className="muted">
                    {[
                      standing.artist,
                      standing.album,
                      group.exact ? t("duplicates.exact") : null,
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </small>
                </header>
                <VersionList
                  versions={group.versions}
                  actions={(version) => (
                    <>
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => void pin(version)}
                        aria-label={t(
                          version.pinned
                            ? "versions.unpinOne"
                            : "versions.pinOne",
                          { path: version.relative_path },
                        )}
                      >
                        {t(version.pinned ? "versions.unpin" : "versions.pin")}
                      </button>
                      {version.received && group.versions.length > 1 ? (
                        <button
                          type="button"
                          className="danger"
                          disabled={busy}
                          onClick={() => setRemoving(version)}
                          aria-label={t("duplicates.deleteOne", {
                            path: version.relative_path,
                          })}
                        >
                          {t("duplicates.delete")}
                        </button>
                      ) : null}
                    </>
                  )}
                />
              </section>
            );
          })}
          {duplicates.hasNextPage ? (
            <button
              type="button"
              disabled={duplicates.isFetchingNextPage}
              onClick={() => void duplicates.fetchNextPage()}
            >
              {t("duplicates.more")}
            </button>
          ) : null}
        </>
      )}
      {removing ? (
        <RemovalDialog
          version={removing}
          busy={busy}
          onConfirm={() => void remove(removing)}
          onClose={() => setRemoving(null)}
        />
      ) : null}
    </section>
  );
}
