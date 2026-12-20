import {
  defaultRangeExtractor,
  measureElement,
  type Range,
  useWindowVirtualizer,
  type VirtualItem,
  windowScroll,
} from "@tanstack/react-virtual";
import {
  type FocusEvent,
  useCallback,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";

/**
 * A list this long or shorter is drawn whole, as every list was.
 *
 * Windowing has a price — the browser's own search finds only what is drawn —
 * and under a hundred items there is nothing to buy with it: an album's
 * tracks, a search answer or a short playlist cost a few thousand elements.
 */
export const DRAWN_WHOLE = 100;

/** How a list lays its items out, read from the page rather than assumed. */
type Shape = {
  /** Items across: the columns of a grid, one for a table or a plain list. */
  lanes: number;
  /** The space between two rows, which the items do not carry. */
  gap: number;
  /** One row's height, without the gap. */
  row: number;
};

/**
 * The last shape each kind of list was seen with.
 *
 * A list that mounts has not been measured yet, and what it is assumed to be
 * decides how tall the page is on its first render — which is the render the
 * browser restores the scroll position against when going back. Remembering
 * the shape makes that first height the true one on every visit but the first.
 */
const remembered = new Map<string, Shape>();

/**
 * The rows' heights as each kind of list last measured them, and for how many
 * rows of how many items.
 *
 * Rows need not be one height — a title on two lines is a few pixels more —
 * and a row far down the page sits where the heights above it put it. A list
 * mounted again with estimates alone would put that row elsewhere, and the
 * reader coming back to it a little off where they left. Given the heights it
 * had, the same list is the same page.
 */
const measured = new Map<
  string,
  { rows: number; lanes: number; items: VirtualItem[] }
>();

/** Whether this browser keeps what is on screen in place as the page above it changes. */
const ANCHORS =
  typeof CSS !== "undefined" &&
  typeof CSS.supports === "function" &&
  CSS.supports("overflow-anchor", "auto");
const NEVER = () => false;

/** What a windowed list draws, in order: an item, or the room of those left out. */
export type WindowEntry =
  | { kind: "item"; index: number; row: number; first: boolean }
  | { kind: "room"; key: string; height: number };

function shapeOf(node: HTMLElement, fallback: Shape): Shape {
  const style = getComputedStyle(node);
  const lanes = style.display.includes("grid")
    ? style.gridTemplateColumns.split(" ").filter(Boolean).length
    : 1;
  const measured = node.querySelector<HTMLElement>("[data-index]");
  return {
    lanes: Math.max(1, lanes),
    gap: Number.parseFloat(style.rowGap) || 0,
    row: measured?.offsetHeight || fallback.row,
  };
}

/**
 * Draws the part of a long list that is on screen, and room for the rest.
 *
 * Every list here used to mount all it held: a grid of five thousand albums
 * was seventy thousand elements, a genre of as many tracks a hundred and
 * seventy thousand, and each star clicked rebuilt them. What is drawn now is
 * the rows the window shows and a few either side.
 *
 * **The items stay in the flow.** They are not positioned: the rows left out
 * are replaced by one empty element of their height before, between and after
 * the ones drawn, so a grid is still laid out by its own stylesheet and a
 * table by the browser. The list's columns, its row gap and a row's height
 * are read from the page, so nothing here knows how a list looks.
 *
 * The page keeps its full height throughout, which is what lets the browser
 * put the scroll position back when the reader returns.
 *
 * `name` says which kind of list this is, so the shape of the last one seen
 * can stand in for a measurement on the first render.
 */
export function useWindowed<Container extends HTMLElement>({
  name,
  count,
  estimate,
  overscan = 6,
}: {
  name: string;
  count: number;
  /** A row's height where none of this kind has been measured yet. */
  estimate: number;
  /** Rows drawn beyond the window, either side. */
  overscan?: number;
}) {
  const windowed = count > DRAWN_WHOLE;
  const node = useRef<Container | null>(null);
  const [shape, setShape] = useState<Shape>(
    () => remembered.get(name) ?? { lanes: 1, gap: 0, row: estimate },
  );
  // Where the list starts in the page: what sits above it — a header, a
  // shelf — is scrolled past before its first row is.
  const [margin, setMargin] = useState(0);
  // The item that last held the focus here is drawn wherever the window is,
  // with the row before its own and the row after. Without it a reader who
  // tabs to a row and then scrolls would have the focused element removed
  // under them, and the next Tab would start from the page's top; without
  // its neighbours, Tab would jump from it to whatever the window shows.
  //
  // The item and not its row: a row is a count of columns, and the same item
  // is in another one once the window narrows. And it is kept when the focus
  // leaves the list — a track's menu takes the focus and gives it back to
  // the row it was opened from, which has to be there to take it.
  const [pinned, setPinned] = useState<number | null>(null);

  const read = useCallback(() => {
    const element = node.current;
    if (!element) return;
    const top = Math.round(
      element.getBoundingClientRect().top + window.scrollY,
    );
    // Within a pixel is the same place: a start that falls on a half would
    // otherwise round one way and then the other.
    setMargin((current) => (Math.abs(current - top) <= 1 ? current : top));
    setShape((current) => {
      const next = shapeOf(element, current);
      remembered.set(name, next);
      // A row's height is remembered for the next visit and no more: rows
      // are measured where they are drawn, and two of them need not agree.
      // Taken as state, the height of whichever row came first decided
      // which rows were drawn, and so which row came first.
      return next.lanes === current.lanes && next.gap === current.gap
        ? current
        : next;
    });
  }, [name]);

  // Before the first paint, and again when the list changes length — a
  // filter typed, a page loaded. What grows above the list is seen by the
  // observer below; a render that only follows the scroll reads nothing.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the count is what a change of may have moved.
  useLayoutEffect(() => {
    if (windowed) read();
  }, [windowed, read, count]);
  useLayoutEffect(() => {
    if (!windowed || typeof ResizeObserver === "undefined") return;
    const element = node.current;
    if (!element) return;
    // The list for its columns, the page for what grows above the list.
    const observer = new ResizeObserver(read);
    observer.observe(element);
    observer.observe(document.body);
    return () => observer.disconnect();
  }, [windowed, read]);

  const rows = Math.ceil(count / shape.lanes);
  const pinnedRow =
    pinned === null || pinned >= count
      ? null
      : Math.floor(pinned / shape.lanes);
  const rangeExtractor = useCallback(
    (range: Range) => {
      const drawn = defaultRangeExtractor(range);
      if (pinnedRow === null) return drawn;
      const kept = new Set(drawn);
      for (const row of [pinnedRow - 1, pinnedRow, pinnedRow + 1]) {
        if (row >= 0 && row < range.count) kept.add(row);
      }
      return kept.size === drawn.length
        ? drawn
        : [...kept].sort((a, b) => a - b);
    },
    [pinnedRow],
  );
  // Read once, at mount: the heights of this very list, if it is the one
  // that was last here.
  const [held] = useState(() => {
    const last = measured.get(name);
    return last && last.rows === rows && last.lanes === shape.lanes
      ? last.items
      : [];
  });
  const virtualizer = useWindowVirtualizer({
    count: rows,
    initialMeasurementsCache: held,
    // A row that measures nothing is one that is not laid out — its page
    // hidden, or no layout at all, as under a test's DOM — and not a row of
    // no height: taken at its word, every row after it would fit the window.
    measureElement: (element, entry, instance) =>
      measureElement(element, entry, instance) || shape.row,
    enabled: windowed,
    estimateSize: () => shape.row,
    gap: shape.gap,
    overscan,
    scrollMargin: margin,
    // Known at the first render, so that it draws rows rather than nothing
    // and waits for an effect: the window's size, and how far it is scrolled.
    initialRect: { width: window.innerWidth, height: window.innerHeight },
    initialOffset: () => window.scrollY,
    rangeExtractor,
    // The page scrolls smoothly, and a correction is not a journey: where
    // the library has to move the page itself, it moves it at once.
    scrollToFn: (offset, options, instance) =>
      windowScroll(offset, { ...options, behavior: "instant" }, instance),
  });

  // A row measured taller or shorter than estimated moves what is under it,
  // and the library scrolls by the difference to hold the page still. The
  // rows here are in the flow, so a browser that anchors its scroll already
  // does that, and the two together would move the page twice. Where the
  // browser does not, the library's correction is the only one and stays.
  if (ANCHORS) virtualizer.shouldAdjustScrollPositionOnItemSizeChange = NEVER;
  const { lanes, gap } = shape;
  const latest = useRef({ rows, lanes, windowed });
  latest.current = { rows, lanes, windowed };
  useLayoutEffect(
    () => () => {
      // A list drawn whole measured nothing, and has nothing to hand on: it
      // must not wipe what a long one of its kind left.
      if (!latest.current.windowed) return;
      measured.set(name, {
        rows: latest.current.rows,
        lanes: latest.current.lanes,
        items: virtualizer.measurementsCache,
      });
    },
    [name, virtualizer],
  );
  const columnsSeen = useRef(lanes);
  // A row of six cards is not as tall as a row of two: when the columns
  // change, the heights held are those of rows that no longer exist.
  // biome-ignore lint/correctness/useExhaustiveDependencies: the columns are what a change of invalidates the heights.
  useLayoutEffect(() => {
    // Not at mount: the heights then are the ones handed on, for these columns.
    if (columnsSeen.current !== lanes) virtualizer.measure();
    columnsSeen.current = lanes;
  }, [lanes]);
  // One ref a row, and the same one while the row is the same. React calls a
  // ref again only when it is another function: an item that moves to another
  // row without being taken down — one removed above it, a filter — has to
  // be handed over anew, or it stays filed under the row it left.
  const refs = useRef(new Map<number, (element: HTMLElement | null) => void>());
  const measureRow = (row: number) => {
    let ref = refs.current.get(row);
    if (!ref) {
      ref = (element) => virtualizer.measureElement(element);
      refs.current.set(row, ref);
    }
    return ref;
  };

  const drawn = virtualizer.getVirtualItems();
  const total = virtualizer.getTotalSize();
  const entries = useMemo<WindowEntry[]>(() => {
    const list: WindowEntry[] = [];
    const items = (row: number) => {
      const from = row * lanes;
      const to = Math.min(count, from + lanes);
      for (let index = from; index < to; index += 1) {
        list.push({ kind: "item", index, row, first: index === from });
      }
    };
    if (!windowed) {
      for (let row = 0; row < rows; row += 1) items(row);
      return list;
    }
    // The room an element takes in a grid is its height and the gap either
    // side of it, so each one gives back the gaps it adds.
    const room = (key: string, space: number, gaps: number) => {
      const height = Math.round(space - gaps * gap);
      if (height > 0) list.push({ kind: "room", key, height });
    };
    let end = margin;
    for (const [position, item] of drawn.entries()) {
      if (position === 0) room("before", item.start - margin, 1);
      else if (item.start - end > gap + 0.5) {
        room(`before-${item.index}`, item.start - end, 2);
      }
      items(item.index);
      end = item.end;
    }
    // Nothing drawn is a window not measured yet: all of it is room.
    room("after", total - (end - margin), drawn.length ? 1 : 0);
    return list;
  }, [windowed, drawn, total, margin, lanes, gap, rows, count]);

  const list = useCallback((element: Container | null) => {
    node.current = element;
  }, []);

  return {
    /** Goes on the element that holds the items: the `ul`, the `tbody`. */
    list,
    entries,
    /** Whether rows are left out, and so whether an item must say its place. */
    windowed,
    /**
     * Go on each item's element. Every item names itself, so the focus can
     * be traced to it; the first of a row is also the one measured.
     */
    item: (entry: Extract<WindowEntry, { kind: "item" }>) =>
      windowed
        ? {
            "data-item": entry.index,
            ...(entry.first
              ? { "data-index": entry.row, ref: measureRow(entry.row) }
              : {}),
          }
        : {},
    /** Goes on the same element as `list`: it keeps the focused item drawn. */
    focus: {
      onFocus: (event: FocusEvent<HTMLElement>) => {
        if (!windowed) return;
        const item = (event.target as HTMLElement)
          .closest<HTMLElement>("[data-item]")
          ?.getAttribute("data-item");
        if (item !== null && item !== undefined) setPinned(Number(item));
      },
    },
  };
}

/**
 * The room of the items a list leaves out, as one of its own: an `li`
 * across every column. Styled here and not in a stylesheet, because it has to
 * undo whatever the list gives its items — padding, a border, a least height.
 */
export function ListRoom({ height }: { height: number }) {
  return (
    <li
      aria-hidden="true"
      style={{
        display: "block",
        height,
        minHeight: 0,
        padding: 0,
        border: 0,
        gridColumn: "1 / -1",
      }}
    />
  );
}

/** The same in a table: a row of one empty cell. */
export function TableRoom({
  height,
  columns,
}: {
  height: number;
  /** How many cells a row of this table has, which this one spans. */
  columns: number;
}) {
  return (
    // biome-ignore lint/a11y/noAriaHiddenOnFocusable: a table row takes no focus, and this one holds nothing that could.
    <tr aria-hidden="true">
      <td colSpan={columns} style={{ height, padding: 0, border: 0 }} />
    </tr>
  );
}
