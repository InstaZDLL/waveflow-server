import { expect, test, vi } from "vitest";

import { readMore } from "./more";

const read = (count: number, isError = false) => ({
  isError,
  data: { pages: Array.from({ length: count }, () => []) },
});

const KEEP = { cancelRefetch: false };

test("asks for the next page once when nothing is being read", async () => {
  const fetchNextPage = vi.fn().mockResolvedValue(read(3));
  const refetch = vi.fn();
  await readMore({ ...read(2), isRefetchError: false, fetchNextPage, refetch });
  expect(fetchNextPage.mock.calls).toEqual([[KEEP]]);
  expect(refetch).not.toHaveBeenCalled();
});

test("waits for the read under way, then asks, and never cancels", async () => {
  // Asked not to cancel, the query hands back the read in flight: the same
  // two pages, read again.
  const fetchNextPage = vi
    .fn()
    .mockResolvedValueOnce(read(2))
    .mockResolvedValueOnce(read(3));
  await readMore({
    ...read(2),
    isRefetchError: false,
    fetchNextPage,
    refetch: vi.fn(),
  });
  expect(fetchNextPage.mock.calls).toEqual([[KEEP], [KEEP]]);
});

test("adds nothing to pages whose read under way fails", async () => {
  const fetchNextPage = vi.fn().mockResolvedValueOnce(read(2, true));
  await readMore({
    ...read(2),
    isRefetchError: false,
    fetchNextPage,
    refetch: vi.fn(),
  });
  expect(fetchNextPage).toHaveBeenCalledTimes(1);
});

test("reads old pages again before asking for more", async () => {
  const order: string[] = [];
  const refetch = vi.fn(async () => {
    order.push("again");
    return read(2);
  });
  const fetchNextPage = vi.fn(async () => {
    order.push("more");
    return read(3);
  });
  await readMore({ ...read(2), isRefetchError: true, fetchNextPage, refetch });
  expect(order).toEqual(["again", "more"]);
  expect(refetch.mock.calls).toEqual([[KEEP]]);
});

test("asks for nothing while old pages cannot be read again", async () => {
  const refetch = vi.fn().mockResolvedValue(read(2, true));
  const fetchNextPage = vi.fn();
  await readMore({ ...read(2), isRefetchError: true, fetchNextPage, refetch });
  expect(fetchNextPage).not.toHaveBeenCalled();
});
