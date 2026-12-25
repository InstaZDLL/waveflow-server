import { type DragEvent, useEffect, useState } from "react";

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
 * **A pointer's way, and not the only one.** A keyboard has no drag and a
 * screen reader cannot follow one, so the list keeps its own controls and
 * this adds to them. Nor is it offered where the pointer is a finger: a touch
 * browser that drags at all starts on a long press, which on a track's row
 * is what opens its menu.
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
  } | null>(null);
  // No drag at all once the list is no longer the one the row was picked up
  // from: see `sameRows`.
  const drag = held && sameRows(held.rows, ids) ? held : null;
  const stale = held !== null && drag === null;
  useEffect(() => {
    if (stale) setDrag(null);
  }, [stale]);
  const active = reorder !== undefined && !reorder.disabled && FINE_POINTER;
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

  return { rowProps };
}
