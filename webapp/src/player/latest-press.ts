import { useEffect, useMemo, useRef } from "react";

/**
 * The latest Play pressed among the cards of one page, whichever kind.
 *
 * A card's tracks are read after the press, so a slower answer for an earlier
 * press must not replace the queue a later one set — and a later press on a
 * card of another kind counts as much as one of the same kind. `press()`
 * starts a request and returns the check that says whether it is still the
 * latest. Leaving the page drops a request still waiting: by the time it
 * answers, the listener may have started something else.
 */
export type LatestPress = { press: () => () => boolean };

export function useLatestPress(): LatestPress {
  const latest = useRef(0);
  useEffect(
    () => () => {
      latest.current += 1;
    },
    [],
  );
  return useMemo(
    () => ({
      press() {
        const mine = ++latest.current;
        return () => mine === latest.current;
      },
    }),
    [],
  );
}
