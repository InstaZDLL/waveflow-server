// Reading a listing whole, and scoping a catalogue call to a library.

import { call } from "./client";

/** Walks the paged endpoint to completion; the server caps a page at 500. */
export async function collect<T>(
  path: string,
  params: Record<string, string> = {},
): Promise<T[]> {
  const pageSize = 500;
  const all: T[] = [];
  for (let offset = 0; ; offset += pageSize) {
    const query = new URLSearchParams({
      ...params,
      limit: String(pageSize),
      offset: String(offset),
    });
    const page = await call<T[]>(`${path}?${query}`);
    all.push(...page);
    if (page.length < pageSize) return all;
  }
}

/**
 * Catalogue calls take the active library, search included since 2026-09-14.
 *
 * It used to be the one that could not, and the screen said so. The reason
 * given was that scoping meant rewriting three FTS queries in a service the
 * frozen Subsonic façade shares — true of the queries, wrong about the
 * sharing: `search2`/`search3` reach a separate method with its own three,
 * and what the two surfaces share is the index and the projections.
 */
export function scoped(
  libraryId: string | undefined,
  extra: Record<string, string> = {},
): Record<string, string> {
  return libraryId ? { ...extra, library_id: libraryId } : extra;
}
