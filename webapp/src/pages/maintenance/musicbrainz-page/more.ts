/**
 * Reads a list's next page without dropping a read that is under way.
 *
 * After a decision the whole list is read again, and so it is at every look
 * at the status. Asking for more in the middle of that would, by default,
 * cancel it and add a page to the old ones: the next offset then counts a
 * list longer than the real one, and an artist is skipped. Asked not to
 * cancel, the query hands back the read in flight instead of starting one,
 * so it is waited for, and the next page is then asked of the list as it is.
 */
export async function readMore(
  fetchNextPage: (options: { cancelRefetch: boolean }) => Promise<unknown>,
  reading: boolean,
): Promise<void> {
  if (reading) await fetchNextPage({ cancelRefetch: false });
  await fetchNextPage({ cancelRefetch: false });
}
