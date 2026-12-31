import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { type FocusOrigin, watchFocusOrigin } from "./focus-origin";

let origin: FocusOrigin;
let one: HTMLButtonElement;
let two: HTMLButtonElement;

/** What a browser does with a press: heard first, then the focus follows. */
function press(target: HTMLElement) {
  target.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }));
  target.focus();
}

function key(code: string) {
  (document.activeElement ?? document.body).dispatchEvent(
    new KeyboardEvent("keydown", { code, bubbles: true }),
  );
}

beforeEach(() => {
  document.body.innerHTML = "<button>one</button><button>two</button>";
  [one, two] = document.querySelectorAll("button") as unknown as [
    HTMLButtonElement,
    HTMLButtonElement,
  ];
  origin = watchFocusOrigin();
});

afterEach(() => origin.stop());

describe("watchFocusOrigin", () => {
  it("tells a press from a key", () => {
    press(one);
    expect(origin.byPress()).toBe(true);
    key("Tab");
    two.focus();
    expect(origin.byPress()).toBe(false);
  });

  it("keeps a press through the keys that move nothing", () => {
    press(one);
    key("Space");
    key("ArrowRight");
    expect(origin.byPress()).toBe(true);
  });

  it("counts focus the code moves as what led to it", () => {
    press(one);
    two.focus();
    expect(origin.byPress()).toBe(true);
    key("Escape");
    one.focus();
    expect(origin.byPress()).toBe(false);
  });

  it("hears a press on what a key had focused already", () => {
    key("Tab");
    one.focus();
    press(one);
    expect(origin.byPress()).toBe(true);
  });

  it("is not changed by leaving the window and coming back", () => {
    const leaveAndReturn = () => {
      key("AltLeft");
      window.dispatchEvent(new Event("blur"));
      document.activeElement?.dispatchEvent(
        new FocusEvent("focusin", { bubbles: true }),
      );
    };
    press(one);
    leaveAndReturn();
    expect(origin.byPress()).toBe(true);

    key("Tab");
    two.focus();
    leaveAndReturn();
    expect(origin.byPress()).toBe(false);
  });

  it("forgets the window once a key has moved the focus back", () => {
    press(one);
    window.dispatchEvent(new Event("blur"));
    one.blur();
    key("Tab");
    one.focus();
    expect(origin.byPress()).toBe(false);
  });
});
