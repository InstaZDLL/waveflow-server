// The acquisition sidecar, as the search screen sees it (WaveFlow Acquisition).
//
// A separate service from the library server: the results are MusicBrainz
// release groups, not songs, and asking for one never touches the catalogue.
// `serverUrl` still applies, so every route resolves under Home Assistant's
// ingress prefix like the rest. There is no bearer here because the sidecar
// sits behind the same nginx vhost and holds no library data of its own.

import { serverUrl } from "./base";

/** One MusicBrainz release group, as the sidecar presents it. */
export type AcquisitionResult = {
  mbid: string;
  title: string;
  artist: string;
  year: number | null;
  /** "Album", "EP", "Album · Live", … */
  kind: string | null;
};

/** The front cover, proxied by the sidecar so the browser stays on our origin. */
export function acquisitionCoverUrl(mbid: string): string {
  return serverUrl(`/acquire/cover?mbid=${encodeURIComponent(mbid)}`);
}

/**
 * Ask MusicBrainz (through the sidecar) for release groups matching `query`.
 * Any failure — the sidecar down, the tunnel gone, a timeout — reads as "no
 * releases": the search screen must still show the library's own answer.
 */
export async function searchAcquisition(
  query: string,
  signal?: AbortSignal,
): Promise<AcquisitionResult[]> {
  try {
    const res = await fetch(
      serverUrl(`/acquire/search?q=${encodeURIComponent(query)}`),
      { signal },
    );
    if (!res.ok) return [];
    return (await res.json()) as AcquisitionResult[];
  } catch {
    return [];
  }
}

/**
 * Request a release. The sidecar finds the best indexer row for it and hands
 * that to rqbit; the torrent never reaches this client. `true` when accepted.
 */
export async function requestAcquisition(
  result: AcquisitionResult,
): Promise<boolean> {
  try {
    const res = await fetch(serverUrl("/acquire/acquire"), {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({
        mbid: result.mbid,
        artist: result.artist,
        title: result.title,
        year: result.year,
      }),
    });
    return res.ok;
  } catch {
    return false;
  }
}
