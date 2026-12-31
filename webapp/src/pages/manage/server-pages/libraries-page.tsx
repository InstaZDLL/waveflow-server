// Manage › Libraries: registering one, scanning it, who may see it, and its
// settings.

import { useQuery } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";

import { addLibrary, startScan } from "../../../api";
import { administrationQuery } from "../../../api/queries";
import { ScanProgress } from "../../../components/catalog/scan-progress";
import { useWatchedScan } from "../../../components/catalog/watched-scan";
import {
  Loading,
  PageHeader,
  useReload,
} from "../../../components/layout/page-shell";
import { useI18n } from "../../../state/i18n";
import { useLibraryScope } from "../../../state/library-scope";
import { LibraryMembersPanel, LibrarySettingsPanel } from "./libraries";

export function LibrariesPage() {
  const { t } = useI18n();
  const reload = useReload(administrationQuery().queryKey);
  // The rail's picker and the catalogue's screens read their own list of
  // libraries, and must hear of one registered or deleted here.
  const { refresh: refreshScope } = useLibraryScope();
  const [notice, setNotice] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState(false);
  // The scan whose progress is on screen — whichever was started last from
  // here. Starting another replaces it rather than stacking panels.
  const { watched, watch, settle } = useWatchedScan();
  const { data, error } = useQuery(administrationQuery());

  async function register(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setFailure(null);
    setNotice(null);
    try {
      const result = await addLibrary(name, path, "private");
      setName("");
      setPath("");
      setNotice(t("admin.initialScan", { id: result.scan_id }));
      watch({ scanId: result.scan_id, libraryId: result.library_id });
      reload();
      refreshScope();
    } catch {
      setFailure(t("admin.libraryError"));
    } finally {
      setBusy(false);
    }
  }

  async function scan(libraryId: string) {
    setFailure(null);
    setNotice(null);
    try {
      const result = await startScan(libraryId);
      setNotice(t("admin.scanQueued", { id: result.scan_id }));
      watch({ scanId: result.scan_id, libraryId });
    } catch {
      setFailure(t("admin.scanError"));
    }
  }

  const header = (
    <PageHeader
      kicker={t("nav.group.server")}
      title={t("admin.libraries")}
      detail={t("manage.librariesDetail")}
    />
  );
  if (!data) {
    return (
      <section className="admin-page">
        {header}
        <Loading error={error} />
      </section>
    );
  }
  const [libraries, users] = data;

  return (
    <section className="admin-page">
      {header}
      {notice ? <p className="notice">{notice}</p> : null}
      {failure ? <p className="error">{failure}</p> : null}
      {watched ? (
        <article className="admin-panel scan-panel">
          <h3>{t("admin.scanning")}</h3>
          <ScanProgress
            scanId={watched.scanId}
            onDone={() => settle(watched.scanId)}
            onUnreadable={() => settle(watched.scanId)}
          />
        </article>
      ) : null}
      <article className="admin-panel admin-new">
        <h3>{t("library.noneAction")}</h3>
        <form
          className="inline-form"
          onSubmit={(event) => void register(event)}
        >
          <input
            value={name}
            onChange={(event) => setName(event.target.value)}
            placeholder={t("admin.libraryName")}
            aria-label={t("admin.libraryName")}
            required
          />
          <input
            value={path}
            onChange={(event) => setPath(event.target.value)}
            placeholder={t("admin.libraryPath")}
            aria-label={t("admin.libraryPath")}
            required
          />
          <button type="submit" disabled={busy}>
            {busy ? t("admin.registering") : t("admin.register")}
          </button>
        </form>
      </article>
      {/* A card per library, so that what opens under one — its members, its
          settings and its deletion — cannot be read as another's. */}
      <div className="stack">
        {libraries.map((library) => (
          <article
            className="user-row library-card"
            key={library.id}
            aria-label={library.name}
          >
            <header>
              <div>
                <strong>{library.name}</strong>
                <span className="muted">{library.visibility}</span>
              </div>
              <button type="button" onClick={() => void scan(library.id)}>
                {t("admin.scan")}
              </button>
            </header>
            <LibraryMembersPanel libraryId={library.id} users={users} />
            <LibrarySettingsPanel
              library={library}
              onScan={(scanId) => watch({ scanId, libraryId: library.id })}
              onDeleted={(message) => {
                setFailure(null);
                setNotice(message);
                refreshScope();
              }}
            />
          </article>
        ))}
      </div>
    </section>
  );
}
