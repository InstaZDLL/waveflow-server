import { useInfiniteQuery, useQueryClient } from "@tanstack/react-query";
import { useMemo, useState } from "react";

import {
  ApiError,
  deleteReceivedFile,
  pinTrackVersion,
  type TrackVersion,
  unpinTrackVersion,
} from "../../../api";
import { duplicatesQuery, versionsMoved } from "../../../api/queries";
import { Loading, PageHeader } from "../../../components/layout/page-shell";
import {
  useVersionFocus,
  VersionList,
} from "../../../components/track/version-list";
import { useI18n } from "../../../state/i18n";
import {
  mayCorrectTracks,
  useLibraryScope,
} from "../../../state/library-scope";
import { RemovalDialog } from "./removal-dialog";
import { takenList } from "./taken";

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
  const { t, locale } = useI18n();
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
  const focus = useVersionFocus();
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
    focus.keep(version.id);
    setBusy(true);
    setNotice(null);
    try {
      await (version.pinned ? unpinTrackVersion : pinTrackVersion)(version.id);
      // Which version stands changed, everywhere one of them was listed.
      await client.invalidateQueries(versionsMoved);
    } catch {
      setNotice({ error: true, text: t("versions.pinFailed") });
      // A refusal says the list is out of date: the version went meanwhile.
      await client.invalidateQueries(versionsMoved);
    } finally {
      setBusy(false);
    }
  }

  async function remove(version: TrackVersion) {
    setBusy(true);
    setNotice(null);
    let said: { error: boolean; text: string };
    try {
      const outcome = await deleteReceivedFile(version.id);
      // What the deletion took, which is not always what the dialog read:
      // a favourite set in between is in this count and not in that one.
      const took = takenList(outcome, locale, t);
      said = {
        error: false,
        // The track is gone in all three; what differs is the file.
        text: [
          outcome.file_removed
            ? t("duplicates.deleted")
            : outcome.removal_pending
              ? t("duplicates.deletedPending")
              : t("duplicates.deletedLeft"),
          took === null ? null : t("duplicates.took", { list: took }),
        ]
          .filter(Boolean)
          .join(" "),
      };
    } catch (error) {
      const status = error instanceof ApiError ? error.status : 0;
      said = {
        error: true,
        text:
          status === 409
            ? t("duplicates.refused")
            : status === 503
              ? t("duplicates.unavailable")
              : status === 404
                ? t("duplicates.gone")
                : t("duplicates.failed"),
      };
    }
    // The dialog goes before anything is read again: left open, it would
    // ask what deleting a track that is gone would take, and say it could
    // not be read.
    setRemoving(null);
    setNotice(said);
    setBusy(false);
    // After a refusal too: it says the list is out of date.
    await client.invalidateQueries(versionsMoved);
  }

  return (
    <section className="duplicates-page" ref={focus.within}>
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
                // By the files it holds, not by the one that stands: a pin changes
                // which stands, and a group mounted afresh would drop the
                // focus of the button that was just pressed.
                key={group.versions
                  .map((version) => version.id)
                  .sort()
                  .join(" ")}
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
                        aria-label={`${t(version.pinned ? "versions.unpin" : "versions.pin")}: ${version.relative_path}`}
                      >
                        {t(version.pinned ? "versions.unpin" : "versions.pin")}
                      </button>
                      {version.received && group.versions.length > 1 ? (
                        <button
                          type="button"
                          className="danger"
                          disabled={busy}
                          onClick={() => setRemoving(version)}
                          aria-label={`${t("duplicates.delete")}: ${version.relative_path}`}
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
          {duplicates.isFetchNextPageError ? (
            <p className="error" role="alert">
              {t("common.loadError")}
            </p>
          ) : null}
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
