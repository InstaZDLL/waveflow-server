import {
  type DragEvent,
  type MouseEvent,
  type PointerEvent,
  type TouchEvent,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

/**
 * What a row dragged to another place in its own list carries. A type of its
 * own, so the list takes a drop of one of its rows and of nothing else: not a
 * file from the desktop, not a row meant for a folder.
 */
export const ROW_DRAG_TYPE = "application/x-waveflow-row";

/**
 * Where the row at `from` ends up, dropped on the row at `over`: before it,
 * or `after` it when the pointer is in its lower half.
 *
 * The answer is the position the row is shown at once it has moved, which is
 * what the server's move takes. Taking the row out first shifts every row
 * under it up by one, so a row dragged downwards lands one short of where the
 * pointer says. `null` when the drop would leave the row where it is.
 */
export function landing(
  from: number,
  over: number,
  after: boolean,
): number | null {
  const gap = after ? over + 1 : over;
  const to = from < gap ? gap - 1 : gap;
  return to === from ? null : to;
}

/**
 * Whether the pointer is one that drags: a mouse or a trackpad. Read once, as
 * the page loads; where it cannot be asked — a test's DOM — rows drag.
 */
const FINE_POINTER =
  typeof window === "undefined" ||
  typeof window.matchMedia !== "function" ||
  window.matchMedia("(pointer: fine)").matches;

/**
 * Whether the list a row was picked up from is still the list on screen: the
 * same rows, in the same order.
 *
 * A drag lasts as long as the hand wants, and a list is read again under it —
 * another device edits the playlist, the library changes. A position alone
 * would then name whichever row had taken the place, and the drop would move
 * a track nobody picked up. Nor can the row be followed to where it went: a
 * playlist may hold one track twice, a copy is told from the other only by
 * its place among them, and that place moves when a copy is added or taken
 * ahead of it. So a list that changed under a drag ends the drag, and the
 * hand picks the row up again from the list as it now is.
 */
export function sameRows(
  picked: readonly string[],
  shown: readonly string[],
): boolean {
  return (
    picked.length === shown.length &&
    picked.every((id, position) => id === shown[position])
  );
}

/** How close to an edge of the window a held row scrolls the page. */
const EDGE_PX = 130;
/** The most it scrolls by, in pixels a frame. */
const EDGE_SPEED = 14;

/**
 * How far the page scrolls in a frame with a finger at `y`: nothing in the
 * middle of the window, and faster the nearer it is to the top or the bottom.
 */
export function edgeScroll(y: number, height: number): number {
  const edge = Math.min(EDGE_PX, height / 3);
  const into = y < edge ? y - edge : Math.max(0, y - (height - edge));
  return Math.round(Math.max(-1, Math.min(1, into / edge)) * EDGE_SPEED);
}

/** How rows are moved by dragging, where a list lets them be. */
export type RowReorder = {
  /** Held while a move is being saved: one edit at a time. */
  disabled: boolean;
  /** The row shown at `from` is to be shown at `to`. */
  onMove: (from: number, to: number) => void;
};

/**
 * Dragging a row of a list to another place in it.
 *
 * Native drag and drop, so the browser scrolls a long list under the pointer
 * as it nears an edge, and nothing here has to. The row under the pointer
 * shows a line on the side the dragged row would land on; dropping it there
 * asks for the move, and dropping it anywhere else asks for nothing.
 *
 * **A finger drags by the grip** at the head of the row, and by nothing else:
 * a touch browser has no native drag, or starts it on a long press, which on a
 * track's row is what opens its menu. The grip takes no scroll and no long
 * press, so a finger put on it holds the row at once; the page is then
 * scrolled from here as the finger nears an edge.
 *
 * **A pointer's way, and not the only one.** A keyboard has no drag and a
 * screen reader cannot follow one, so the list keeps its own controls and
 * this adds to them.
 */
export function useRowReorder(
  reorder: RowReorder | undefined,
  /** Each row's own name, in the list's order: what a drag is held to. */
  ids: readonly string[],
) {
  const [held, setDrag] = useState<{
    from: number;
    /** The list the row was picked up from, as it then was. */
    rows: readonly string[];
    over: number | null;
    after: boolean;
    /** The finger that holds the row, or `null` for the browser's own drag. */
    finger: number | null;
  } | null>(null);
  // No drag at all once the list is no longer the one the row was picked up
  // from: see `sameRows`.
  const drag = held && sameRows(held.rows, ids) ? held : null;
  const stale = held !== null && drag === null;
  useEffect(() => {
    if (stale) setDrag(null);
  }, [stale]);
  const movable = reorder !== undefined && !reorder.disabled;
  const active = movable && FINE_POINTER;
  const live = held !== null;

  // A drag ends on the row it started from, which a long list may have taken
  // down by then: it draws the rows on screen, and the page scrolls under a
  // drag. So the end is heard on the document, wherever it lands, and the
  // line goes as soon as the pointer is over no row at all — it would
  // otherwise promise a drop that does nothing.
  useEffect(() => {
    if (!live) return;
    const end = () => setDrag(null);
    const stray = (event: Event) => {
      const over = event.target instanceof Element ? event.target : null;
      if (over?.closest("tr[draggable]")) return;
      setDrag((current) =>
        current && current.over !== null
          ? { ...current, over: null, after: false }
          : current,
      );
    };
    document.addEventListener("dragend", end);
    document.addEventListener("drop", end);
    document.addEventListener("dragover", stray);
    return () => {
      document.removeEventListener("dragend", end);
      document.removeEventListener("drop", end);
      document.removeEventListener("dragover", stray);
    };
  }, [live]);

  // What the finger's listeners read as it lifts, and not as it landed.
  const latest = useRef({ ids, reorder, movable });
  useLayoutEffect(() => {
    latest.current = { ids, reorder, movable };
  });
  const finger = held?.finger ?? null;
  const from = held?.from ?? null;
  const picked = held?.rows ?? null;
  useEffect(() => {
    if (finger === null || from === null || picked === null) return;
    let at: { x: number; y: number } | null = null;
    let spot: { over: number; after: boolean } | null = null;
    let frame = 0;
    const look = () => {
      if (!at) return;
      const row = document
        .elementFromPoint(at.x, at.y)
        ?.closest<HTMLElement>("[data-reorder]");
      const box = row?.getBoundingClientRect();
      spot =
        row && box
          ? {
              over: Number(row.dataset.reorder),
              after: at.y > box.top + box.height / 2,
            }
          : null;
      const over = spot?.over ?? null;
      const after = spot?.after ?? false;
      setDrag((current) =>
        current && (current.over !== over || current.after !== after)
          ? { ...current, over, after }
          : current,
      );
    };
    const roll = () => {
      const by = at ? edgeScroll(at.y, window.innerHeight) : 0;
      if (by) {
        window.scrollBy({ top: by, behavior: "instant" });
        look();
      }
      frame = requestAnimationFrame(roll);
    };
    const move = (event: globalThis.PointerEvent) => {
      if (event.pointerId !== finger) return;
      at = { x: event.clientX, y: event.clientY };
      look();
    };
    const lift = (event: globalThis.PointerEvent) => {
      if (event.pointerId !== finger) return;
      setDrag(null);
      const now = latest.current;
      if (!spot || !now.movable || !sameRows(picked, now.ids)) return;
      const to = landing(from, spot.over, spot.after);
      if (to !== null) now.reorder?.onMove(from, to);
    };
    const drop = (event: globalThis.PointerEvent) => {
      if (event.pointerId === finger) setDrag(null);
    };
    document.addEventListener("pointermove", move);
    document.addEventListener("pointerup", lift);
    document.addEventListener("pointercancel", drop);
    frame = requestAnimationFrame(roll);
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener("pointermove", move);
      document.removeEventListener("pointerup", lift);
      document.removeEventListener("pointercancel", drop);
    };
  }, [finger, from, picked]);

  /** What the grip of the row at `position` answers: a finger, and no more. */
  function gripProps(position: number) {
    return {
      onPointerDown: (event: PointerEvent<HTMLElement>) => {
        // A mouse drags the row natively, where rows are draggable: on a
        // tablet, whose first pointer is a finger, they are not.
        if (event.pointerType === "mouse" && (active || event.button !== 0))
          return;
        if (!movable || held) return;
        setDrag({
          from: position,
          rows: ids,
          over: null,
          after: false,
          finger: event.pointerId,
        });
      },
      // The row's own long press opens its menu: not from here.
      onTouchStart: (event: TouchEvent<HTMLElement>) => event.stopPropagation(),
      onContextMenu: (event: MouseEvent<HTMLElement>) => {
        if (held?.finger == null) return;
        event.preventDefault();
        event.stopPropagation();
      },
    };
  }

  function rowProps(position: number) {
    // One shape either way, so the table reads `className` without asking.
    if (!reorder) return { className: "" };
    const target =
      drag && drag.over === position
        ? landing(drag.from, position, drag.after)
        : null;
    const marks = [
      drag?.from === position ? "dragging" : "",
      target === null ? "" : drag?.after ? "drop-after" : "drop-before",
    ].filter(Boolean);
    return {
      "data-reorder": position,
      draggable: active || undefined,
      className: marks.join(" "),
      onDragStart: (event: DragEvent<HTMLElement>) => {
        if (!active) return;
        event.dataTransfer.effectAllowed = "move";
        event.dataTransfer.setData(ROW_DRAG_TYPE, String(position));
        setDrag({
          from: position,
          rows: ids,
          over: null,
          after: false,
          finger: null,
        });
      },
      onDragOver: (event: DragEvent<HTMLElement>) => {
        // Only a row of this list, picked up here: the type says a row is
        // being dragged, and the state that it is one of ours.
        if (!drag || !event.dataTransfer.types.includes(ROW_DRAG_TYPE)) return;
        event.preventDefault();
        event.dataTransfer.dropEffect = "move";
        const box = event.currentTarget.getBoundingClientRect();
        const after = event.clientY > box.top + box.height / 2;
        if (drag.over !== position || drag.after !== after) {
          setDrag({ ...drag, over: position, after });
        }
      },
      onDrop: (event: DragEvent<HTMLElement>) => {
        if (!drag || !event.dataTransfer.types.includes(ROW_DRAG_TYPE)) return;
        event.preventDefault();
        const box = event.currentTarget.getBoundingClientRect();
        const to = landing(
          drag.from,
          position,
          event.clientY > box.top + box.height / 2,
        );
        setDrag(null);
        if (to !== null && active) reorder.onMove(drag.from, to);
      },
    };
  }

  return { rowProps, gripProps };
}
