// The overview's panel on the active library: its last scan, and a new one.

import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";

import { type Library, startScan } from "../../../api";
import { ScanProgress } from "../../../components/catalog/scan-progress";
import { Icon } from "../../../components/layout/icons";
import { type TranslationKey, useI18n } from "../../../state/i18n";
import {
  mayCorrectTracks,
  useLibraryScope,
} from "../../../state/library-scope";

const ROLE: Record<Library["role"], TranslationKey> = {
  owner: "admin.roleOwner",
  manager: "admin.roleManager",
  listener: "admin.roleListener",
};

/** The keys of the counts drawn above the panel, which a scan moves. */
const COUNTS = ["attention", "missing", "quality", "duplicates", "enrichment"];

export function LibraryPanel({ library }: { library: Library }) {
  const { t, locale } = useI18n();
  const client = useQueryClient();
  const { refresh } = useLibraryScope();
  const [scan, setScan] = useState<string | null>(null);
  const [running, setRunning] = useState(false);
  const [failed, setFailed] = useState(false);

  async function start() {
    setRunning(true);
    setFailed(false);
    try {
      const result = await startScan(library.id);
      setScan(result.scan_id);
    } catch {
      setFailed(true);
    } finally {
      setRunning(false);
    }
  }

  function ended() {
    // The date of the last scan is the scope's, and the counts are the cards'.
    refresh();
    for (const key of COUNTS) {
      void client.invalidateQueries({ queryKey: [key, library.id] });
    }
  }

  const last = library.last_scan_completed_at;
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
      {scan ? <ScanProgress scanId={scan} onDone={ended} /> : null}
    </article>
  );
}
