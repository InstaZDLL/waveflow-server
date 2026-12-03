import { useState } from "react";

import {
  type AcquisitionResult,
  acquisitionCoverUrl,
  requestAcquisition,
} from "../../api/acquisition";
import { useI18n } from "../../state/i18n";
import { Icon } from "../layout/icons";

/** How one card's request is going, keyed by its mbid. */
type RequestState = "idle" | "busy" | "done" | "failed";

/**
 * A release group's cover, proxied by the sidecar. A missing cover falls back
 * to the record's initial in the catalogue's own fallback style, so a card is
 * never a broken image.
 */
function Cover({ result }: { result: AcquisitionResult }) {
  const [failed, setFailed] = useState(false);
  if (failed) {
    return (
      <div className="cover cover-fallback" aria-hidden="true">
        <span>{(result.title[0] ?? "?").toUpperCase()}</span>
      </div>
    );
  }
  return (
    <img
      className="cover"
      src={acquisitionCoverUrl(result.mbid)}
      alt=""
      loading="lazy"
      onError={() => setFailed(true)}
    />
  );
}

/**
 * The MusicBrainz answer under a search: release groups that are not in the
 * library, drawn as the catalogue draws its own albums — cover, title, artist,
 * year — with one Request button. No torrent, no indexer, no size: how the
 * release is fetched is the sidecar's business, as it is kroma's.
 */
export function AcquisitionResults({
  results,
  searching,
}: Readonly<{
  results: AcquisitionResult[];
  searching: boolean;
}>) {
  const { t } = useI18n();
  const [state, setState] = useState<Record<string, RequestState>>({});

  if (searching) {
    return (
      <p className="muted acquisition-status" role="status">
        {t("acquisition.searching")}
      </p>
    );
  }

  if (results.length === 0) {
    return null;
  }

  async function request(result: AcquisitionResult) {
    setState((current) => ({ ...current, [result.mbid]: "busy" }));
    const ok = await requestAcquisition(result);
    setState((current) => ({
      ...current,
      [result.mbid]: ok ? "done" : "failed",
    }));
  }

  return (
    <section className="acquisition-section">
      <h3>{t("acquisition.sectionTitle")}</h3>
      <p className="muted acquisition-hint">{t("acquisition.sectionHint")}</p>
      <ul className="grid">
        {results.map((result) => {
          const status = state[result.mbid] ?? "idle";
          const detail = [result.artist, result.year, result.kind]
            .filter((part) => part !== null && part !== "")
            .join(" · ");
          return (
            <li key={result.mbid}>
              <Cover result={result} />
              <strong>{result.title}</strong>
              <span className="muted">{detail}</span>
              <button
                type="button"
                className="request-release"
                disabled={status === "busy" || status === "done"}
                onClick={() => void request(result)}
              >
                <Icon name="download" size={16} />
                <span>
                  {status === "done"
                    ? t("acquisition.requested")
                    : status === "failed"
                      ? t("acquisition.failed")
                      : t("acquisition.request")}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
