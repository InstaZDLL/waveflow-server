/** What a read of the list came to. */
type Read = { isError: boolean; data?: { pages: unknown[] } };

/** The part of an infinite query's result that asking for more needs. */
type Listing = {
  data?: { pages: unknown[] };
  /** The last read of the pages already there failed: they are old. */
  isRefetchError: boolean;
  fetchNextPage: (options: { cancelRefetch: boolean }) => Promise<Read>;
  refetch: (options: { cancelRefetch: boolean }) => Promise<Read>;
};

const pages = (read: { data?: { pages: unknown[] } }) =>
  read.data?.pages.length ?? 0;

/**
 * Reads a list's next page without dropping a read that is under way, and
 * never from pages that are known to be old.
 *
 * After a decision the whole list is read again, and so it is at every look
 * at the status. Asking for more in the middle of that would, by default,
 * cancel it and add a page to the old ones: the next offset then counts a
 * list longer than the real one, and a row is skipped. Asked not to cancel,
 * the query hands back the read in flight instead of starting one. So the
 * first answer is looked at: a page more means the next page was read and
 * there is nothing left to do; the same pages mean a read under way was
 * waited for, and the next page is then asked of the list as it is.
 *
 * A read that failed leaves the old pages in place. Nothing is added to
 * them, now or at a later click: they are read again first, and the next
 * page is asked for only once that has worked.
 */
export async function readMore(listing: Listing): Promise<void> {
  let had = pages(listing);
  if (listing.isRefetchError) {
    const again = await listing.refetch({ cancelRefetch: false });
    if (again.isError) return;
    had = pages(again);
  }
  const first = await listing.fetchNextPage({ cancelRefetch: false });
  if (first.isError || pages(first) > had) return;
  await listing.fetchNextPage({ cancelRefetch: false });
}
