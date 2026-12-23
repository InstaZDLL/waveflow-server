import { expect, test, vi } from "vitest";

import { readMore } from "./more";

test("asks for the next page once when nothing is being read", async () => {
  const fetchNextPage = vi.fn().mockResolvedValue(undefined);
  await readMore(fetchNextPage, false);
  expect(fetchNextPage.mock.calls).toEqual([[{ cancelRefetch: false }]]);
});

test("waits for the read under way, and never cancels it", async () => {
  const order: string[] = [];
  let release = () => {};
  const underWay = new Promise<void>((resolve) => {
    release = resolve;
  });
  const fetchNextPage = vi
    .fn()
    // Asked not to cancel, the query hands back the read in flight.
    .mockImplementationOnce(async () => {
      await underWay;
      order.push("read again");
    })
    .mockImplementationOnce(async () => {
      order.push("next page");
    });

  const more = readMore(fetchNextPage, true);
  await Promise.resolve();
  expect(fetchNextPage).toHaveBeenCalledTimes(1);
  release();
  await more;

  expect(order).toEqual(["read again", "next page"]);
  expect(fetchNextPage.mock.calls).toEqual([
    [{ cancelRefetch: false }],
    [{ cancelRefetch: false }],
  ]);
});
