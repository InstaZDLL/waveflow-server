import { useState } from "react";

import {
  type AcquisitionResult,
  requestAcquisition,
} from "../../api/acquisition";
import { useI18n } from "../../state/i18n";
import { Icon } from "../layout/icons";

/** How one row's request is going, keyed by the release it belongs to. */
type RequestState = "idle" | "busy" | "done" | "failed";

/** A release's stable identity across renders: its magnet, or a title fallback. */
function keyOf(result: AcquisitionResult): string {
  return result.magnet ?? `${result.indexer}:${result.title}`;
}

/**
 * The indexers' answer under a search: releases that are not in the library,
 * each with the one act that matters — request it. Styled as the catalogue's
 * own table, because a person should not be able to tell where the library
 * ends and acquisition begins until they read the heading.
 *
 * No card, no dialog, no separate page: the point of following kroma here is
 * that the missing thing appears where the found things would have, and asking
 * for it is one click away from the search that revealed it.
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
    if (!result.magnet) return;
    const key = keyOf(result);
    setState((current) => ({ ...current, [key]: "busy" }));
    const ok = await requestAcquisition(result.magnet);
    setState((current) => ({ ...current, [key]: ok ? "done" : "failed" }));
  }

  return (
    <section className="acquisition-section">
      <h3>{t("acquisition.sectionTitle")}</h3>
      <p className="muted acquisition-hint">{t("acquisition.sectionHint")}</p>
      <div className="songs-scroll">
        <table className="songs acquisition">
          <thead>
            <tr>
              <th scope="col">{t("acquisition.title")}</th>
              <th scope="col" className="acquisition-size-heading">
                {t("acquisition.size")}
              </th>
              <th scope="col" className="acquisition-seeds-heading">
                {t("acquisition.seeds")}
              </th>
              <th scope="col" className="acquisition-action-heading">
                {t("acquisition.request")}
              </th>
            </tr>
          </thead>
          <tbody>
            {results.map((result) => {
              const key = keyOf(result);
              const status = state[key] ?? "idle";
              return (
                <tr key={key}>
                  <td>
                    <div className="song-title">
                      <span>
                        {result.title}
                        <small>{result.indexer}</small>
                      </span>
                    </div>
                  </td>
                  <td className="muted song-duration">{result.size ?? "?"}</td>
                  <td className="muted acquisition-seeds">
                    {result.seeds ?? 0}
                  </td>
                  <td className="acquisition-action">
                    <button
                      type="button"
                      className="request-action"
                      disabled={
                        status === "busy" || status === "done" || !result.magnet
                      }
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
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </section>
  );
}
