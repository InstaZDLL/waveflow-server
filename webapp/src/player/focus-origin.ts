// How the control that has the focus came to have it: by a press, or by a key.

/** What {@link watchFocusOrigin} answers. */
export type FocusOrigin = {
  /** Whether the focus came from the mouse, a finger or a pen. */
  byPress: () => boolean;
  stop: () => void;
};

/**
 * Follows the focus, and remembers whether a press put it where it is.
 *
 * `:focus-visible` looks like the same question and is not: any key makes the
 * focused control match it, so by the time a key is heard it always says yes.
 *
 * **Focus the code moves counts as what led to it.** A menu or a dialog that
 * opens under a click focuses its first control, which nobody chose and which
 * wears no ring; one opened with a key does the same for somebody who is
 * steering with the keyboard. A click made by an assistive technology raises
 * no press, so what it focuses counts as the keyboard's.
 */
export function watchFocusOrigin(): FocusOrigin {
  let pressing = false;
  let byPress = false;
  // What had the focus when the window lost it. Coming back gives it the focus
  // again, by the key that switched windows or by nothing the page heard, and
  // it is still there for the reason it was.
  let returning: Element | null = null;

  const press = (event: Event) => {
    pressing = true;
    returning = null;
    // A press on what already has the focus moves nothing, so says nothing.
    if (document.activeElement?.contains(event.target as Node)) byPress = true;
  };
  const key = () => {
    pressing = false;
    returning = null;
  };
  const focus = (event: Event) => {
    if (event.target !== returning) byPress = pressing;
    returning = null;
  };
  const leave = () => {
    returning = document.activeElement;
  };

  // Captured: what a key or a press does to the focus happens after these.
  document.addEventListener("pointerdown", press, true);
  document.addEventListener("keydown", key, true);
  document.addEventListener("focusin", focus, true);
  window.addEventListener("blur", leave);
  return {
    byPress: () => byPress,
    stop: () => {
      document.removeEventListener("pointerdown", press, true);
      document.removeEventListener("keydown", key, true);
      document.removeEventListener("focusin", focus, true);
      window.removeEventListener("blur", leave);
    },
  };
}
