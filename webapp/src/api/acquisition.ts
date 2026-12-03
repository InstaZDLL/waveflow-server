// The acquisition sidecar, as the search screen sees it (WaveFlow Acquisition).
//
// A separate service from the library server: indexer results are not songs,
// and asking it never touches the catalogue. `serverUrl` still applies, so the
// two routes resolve under Home Assistant's ingress prefix like every other
// request. There is no bearer here because the sidecar sits behind the same
// nginx vhost and holds no library data of its own to protect.

import { serverUrl } from "./base";

/** One release an indexer answered with. Mirrors the sidecar's `TorrentResult`. */
export type AcquisitionResult = {
  indexer: string;
  title: string;
  size: string | null;
  seeds: number | null;
  peers: number | null;
  magnet: string | null;
};

/**
 * Ask the indexers for `query`. Any failure — the sidecar down, the tunnel
 * gone, a timeout — reads as "no releases": the search screen must still show
 * the library's own answer, and a request nobody has to act on is not worth a
 * red banner over it.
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
 * Hand a magnet to the sidecar, which passes it to rqbit. `true` when it was
 * accepted; the download itself happens on the server's clock, not this one.
 */
export async function requestAcquisition(magnet: string): Promise<boolean> {
  try {
    const res = await fetch(serverUrl("/acquire/acquire"), {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ magnet }),
    });
    return res.ok;
  } catch {
    return false;
  }
}
