import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useRef } from "react";

/** A scan started from this tab, and the library it reads. */
export type WatchedScan = { scanId: string; libraryId: string };

const KEY = ["watched-scan"] as const;

/**
 * The scan last started from this tab, held for its pages together.
 *
 * Manage is several pages, and a scan outlasts a visit to any of them: kept by
 * the page that started it, its progress was gone on the way to Accounts and
 * back. In the query cache, which a sign-out empties, and fetched from
 * nowhere.
 *
 * How it ended is told once. A scan that ends on screen is dropped as the page
 * is left; one that ended while another page was open says so on the way back,
 * since nobody has read it yet, and is dropped then. One that is no longer
 * there, its library deleted, is dropped the same way; one the server could
 * not tell of just then is kept, and asked for again.
 */
export function useWatchedScan() {
  const client = useQueryClient();
  const { data: watched = null } = useQuery<WatchedScan | null>({
    queryKey: KEY,
    queryFn: () => null,
    enabled: false,
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: Number.POSITIVE_INFINITY,
  });
  const over = useRef<string | null>(null);
  const watch = useCallback(
    (scan: WatchedScan) => client.setQueryData(KEY, scan),
    [client],
  );
  /** Nothing more will come of it: it stays until the page is left. */
  const settle = useCallback((scanId: string) => {
    over.current = scanId;
  }, []);
  useEffect(
    () => () => {
      const held = client.getQueryData<WatchedScan | null>(KEY);
      if (held && held.scanId === over.current) client.setQueryData(KEY, null);
    },
    [client],
  );
  return { watched, watch, settle };
}
