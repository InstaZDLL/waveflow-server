import { useState } from "react";

import {
  type AcquisitionResult,
  acquisitionCoverUrl,
  type RequestStatus,
  requestAcquisition,
} from "../../api/acquisition";
import { useI18n } from "../../state/i18n";
import { Icon } from "../layout/icons";
import { ReleaseDialog } from "./release-dialog";

type Outcome = RequestStatus | "busy" | "idle";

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
 * library, drawn as the catalogue draws its own albums. A card opens the
 * release's details; the small button on the sleeve requests it. No torrent,
 * no indexer, no size — as it is in kroma.
 */
export function AcquisitionResults({
  results,
  searching,
}: Readonly<{
  results: AcquisitionResult[];
  searching: boolean;
}>) {
  const { t } = useI18n();
  const [state, setState] = useState<Record<string, Outcome>>({});
  const [opened, setOpened] = useState<AcquisitionResult | null>(null);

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
    const outcome = await requestAcquisition(result);
    setState((current) => ({ ...current, [result.mbid]: outcome }));
  }

  return (
    <section className="acquisition-section">
      <h3>{t("acquisition.sectionTitle")}</h3>
      <p className="muted acquisition-hint">{t("acquisition.sectionHint")}</p>
      <ul className="grid acquisition-grid">
        {results.map((result) => {
          const status = state[result.mbid] ?? "idle";
          const detail = [result.artist, result.year, result.kind]
            .filter((part) => part !== null && part !== "")
            .join(" · ");
          const label =
            status === "acquired"
              ? t("acquisition.requested")
              : status === "pending"
                ? t("acquisition.pending")
                : status === "notfound"
                  ? t("acquisition.notFound")
                  : status === "unauthorized"
                    ? t("acquisition.signIn")
                    : status === "failed"
                      ? t("acquisition.failed")
                      : t("acquisition.request");
          const done =
            status === "acquired" ||
            status === "pending" ||
            status === "unauthorized";
          return (
            <li key={result.mbid} className="release-item">
              <button
                type="button"
                className="release-open"
                onClick={() => setOpened(result)}
              >
                <Cover result={result} />
                <strong>{result.title}</strong>
                <span className="muted">{detail}</span>
              </button>
              <button
                type="button"
                className={`release-request state-${status}`}
                disabled={status === "busy" || done}
                aria-label={`${label}: ${result.title}`}
                title={label}
                onClick={() => void request(result)}
              >
                <Icon name="download" size={16} />
              </button>
            </li>
          );
        })}
      </ul>
      {opened ? (
        <ReleaseDialog result={opened} onClose={() => setOpened(null)} />
      ) : null}
    </section>
  );
}
