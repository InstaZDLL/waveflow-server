import { type MouseEvent, type PointerEvent, useRef } from "react";

/** Whether a press fell on the dialog's backdrop: on it, outside its box. */
function onBackdrop(event: MouseEvent<HTMLDialogElement>) {
  const node = event.currentTarget;
  if (event.target !== node) return false;
  const box = node.getBoundingClientRect();
  return (
    event.clientX < box.left ||
    event.clientX > box.right ||
    event.clientY < box.top ||
    event.clientY > box.bottom
  );
}

/**
 * Closes a `<dialog>` by a click on its backdrop, for one with a field in it.
 *
 * The press has to **start** there too: a name selected by dragging out of
 * the window ends in a click on the dialog itself, and would close it with
 * what was typed. Escape closes a `<dialog>` natively, which is the keyboard's
 * way.
 */
export function useBackdropClose() {
  const began = useRef(false);
  return {
    onPointerDown: (event: PointerEvent<HTMLDialogElement>) => {
      began.current = onBackdrop(event);
    },
    onClick: (event: MouseEvent<HTMLDialogElement>) => {
      if (began.current && onBackdrop(event)) event.currentTarget.close();
      began.current = false;
    },
  };
}
