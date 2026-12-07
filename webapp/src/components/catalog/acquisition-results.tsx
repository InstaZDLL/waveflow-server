import { useQuery } from "@tanstack/react-query";
import { useMemo, useState } from "react";

import {
  type AcquisitionResult,
  acquisitionCoverUrl,
  currentUser,
  getMyAcquisitionRequests,
  type RequestStatus,
  requestAcquisition,
} from "../../api";
import { useI18n } from "../../state/i18n";
import { Icon } from "../layout/icons";
import { ReleaseDialog } from "./release-dialog";

type Outcome = RequestStatus | "busy" | "idle";

/** A release's identity across the queue: MusicBrainz id first, else names. */
function nameKey(artist: string, title: string): string {
  return `${artist.trim().toLowerCase()}|${title.trim().toLowerCase()}`;
}

function statusOfRequest(status: string): Outcome | null {
  switch (status) {
    case "pending":
      return "pending";
    case "approved":
      return "approved";
    case "acquiring":
      return "acquiring";
    case "importing":
      return "importing";
    case "completed":
      return "completed";
    case "not_found":
      return "not_found";
    case "failed":
      return "failed";
    case "refused":
      return "refused";
    case "cancelled":
      return "cancelled";
    default:
      return null;
  }
}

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
      src={acquisitionCoverUrl(result.cover_url)}
      alt=""
      loading="lazy"
      onError={() => setFailed(true)}
    />
  );
}

/**
 * The MusicBrainz answer under a search: release groups that are not in the
 * library, drawn as the catalogue draws its own albums. A card opens the
 * release's details; the small button on the sleeve requests it. Once asked
 * for, the card says so — and keeps saying it after a reload, because the
 * queue remembers the request. No torrent, no indexer, no size.
 */
export function AcquisitionResults({
  results,
  searching,
  libraryId,
}: Readonly<{
  results: AcquisitionResult[];
  searching: boolean;
  libraryId?: string;
}>) {
  const { t } = useI18n();
  const [state, setState] = useState<Record<string, Outcome>>({});
  const [opened, setOpened] = useState<AcquisitionResult | null>(null);
  const username = currentUser()?.username;

  // The listener's own requests, so a status survives leaving the page and
  // an approval shows up on the card without another search.
  const ownRequests = useQuery({
    queryKey: ["acquisition", "requests", "mine", username ?? null],
    queryFn: () => getMyAcquisitionRequests(),
    enabled: Boolean(username),
    refetchInterval: 5000,
    staleTime: 0,
  });

  const persisted = useMemo(() => {
    const map: Record<string, Outcome> = {};
    for (const request of ownRequests.data ?? []) {
      const status = statusOfRequest(request.status);
      if (!status) continue;
      map[nameKey(request.artist, request.title)] = status;
      if (request.release_group_mbid) {
        map[`mbid:${request.release_group_mbid}`] = status;
      }
    }
    return map;
  }, [ownRequests.data]);

  function labelFor(status: Outcome): string {
    switch (status) {
      case "completed":
        return t("acquisition.requested");
      case "approved":
        return t("acquisition.approved");
      case "acquiring":
      case "importing":
        return t("acquisition.searching");
      case "pending":
        return t("acquisition.pending");
      case "refused":
      case "cancelled":
        return t("acquisition.refused");
      case "not_found":
        return t("acquisition.notFound");
      case "unauthorized":
        return t("acquisition.signIn");
      case "failed":
        return t("acquisition.failed");
      case "busy":
        return "…";
      default:
        return t("acquisition.request");
    }
  }

  function statusFor(result: AcquisitionResult): Outcome {
    return (
      state[result.mbid] ??
      persisted[`mbid:${result.mbid}`] ??
      persisted[nameKey(result.artist, result.title)] ??
      "idle"
    );
  }

  function isDone(status: Outcome): boolean {
    return status !== "idle" && status !== "busy" && status !== "failed";
  }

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
    if (!libraryId) return;
    setState((current) => ({ ...current, [result.mbid]: "busy" }));
    const outcome = await requestAcquisition(result, libraryId);
    setState((current) => ({ ...current, [result.mbid]: outcome }));
    void ownRequests.refetch();
  }

  return (
    <section className="acquisition-section">
      <h3>{t("acquisition.sectionTitle")}</h3>
      <p className="muted acquisition-hint">{t("acquisition.sectionHint")}</p>
      <ul className="grid acquisition-grid">
        {results.map((result) => {
          const status = statusFor(result);
          const label = labelFor(status);
          const done = isDone(status);
          const detail = [result.artist, result.year, result.kind]
            .filter((part) => part !== null && part !== "")
            .join(" · ");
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
              {status !== "idle" && status !== "busy" ? (
                <span
                  className={`release-state state-${status}`}
                  aria-live="polite"
                >
                  {label}
                </span>
              ) : null}
              {!done ? (
                <button
                  type="button"
                  className={`release-request state-${status}`}
                  disabled={status === "busy" || !libraryId}
                  aria-label={`${label}: ${result.title}`}
                  title={label}
                  onClick={() => void request(result)}
                >
                  <Icon name="download" size={16} />
                </button>
              ) : null}
            </li>
          );
        })}
      </ul>
      {opened ? (
        <ReleaseDialog
          result={opened}
          libraryId={libraryId}
          status={statusFor(opened)}
          onStatus={(status) => {
            setState((current) => ({ ...current, [opened.mbid]: status }));
            void ownRequests.refetch();
          }}
          onClose={() => setOpened(null)}
        />
      ) : null}
    </section>
  );
}
