// The overview's panel on the active library: its last scan, and a new one.

import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";

import { type Library, startScan } from "../../../api";
import { libraryStateQuery } from "../../../api/queries";
import { ScanProgress } from "../../../components/catalog/scan-progress";
import { useWatchedScan } from "../../../components/catalog/watched-scan";
import { Icon } from "../../../components/layout/icons";
import { type TranslationKey, useI18n } from "../../../state/i18n";
import { mayCorrectTracks } from "../../../state/library-scope";

const ROLE: Record<Library["role"], TranslationKey> = {
  owner: "admin.roleOwner",
  manager: "admin.roleManager",
  listener: "admin.roleListener",
};

/** The keys of what a scan moves here: its own date, and the cards' counts. */
const MOVED = [
  "library-state",
  "attention",
  "missing",
  "quality",
  "duplicates",
  "enrichment",
];

export function LibraryPanel({ library }: { library: Library }) {
  const { t, locale } = useI18n();
  const client = useQueryClient();
  // Read here and not from the scope, which is the list as it was when the
  // tab opened. Refreshing that one instead would start the library feed
  // again from its head, past the changes the scan has just made.
  const { data: state = library } = useQuery(libraryStateQuery(library.id));
  const { watched, watch, settle } = useWatchedScan();
  const scan = watched?.libraryId === library.id ? watched.scanId : null;
  const [running, setRunning] = useState(false);
  const [failed, setFailed] = useState(false);

  async function start() {
    setRunning(true);
    setFailed(false);
    try {
      const result = await startScan(library.id);
      watch({ scanId: result.scan_id, libraryId: library.id });
    } catch {
      setFailed(true);
    } finally {
      setRunning(false);
    }
  }

  function ended(scanId: string) {
    settle(scanId);
    for (const key of MOVED) {
      void client.invalidateQueries({ queryKey: [key, library.id] });
    }
  }

  const last = state.last_scan_completed_at;
  return (
    <article className="admin-panel overview-library">
      <h3>{library.name}</h3>
      <p className="muted">
        {t(ROLE[library.role])}
        {" · "}
        {last === null
          ? t("overview.neverScanned")
          : t("overview.lastScan", {
              when: new Intl.DateTimeFormat(locale, {
                dateStyle: "medium",
                timeStyle: "short",
              }).format(last),
            })}
      </p>
      {/* The server takes a scan from a library's owners and managers. */}
      {mayCorrectTracks(library) ? (
        <button
          type="button"
          className="action-primary"
          disabled={running}
          onClick={() => void start()}
        >
          <Icon name="scan" size={18} />
          {t("admin.scan")}
        </button>
      ) : null}
      {failed ? (
        <p className="error" role="alert">
          {t("admin.scanError")}
        </p>
      ) : null}
      {scan ? (
        <ScanProgress
          scanId={scan}
          onDone={() => ended(scan)}
          onUnreadable={() => settle(scan)}
        />
      ) : null}
    </article>
  );
}
