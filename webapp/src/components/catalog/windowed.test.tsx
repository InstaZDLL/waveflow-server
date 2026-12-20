import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { DRAWN_WHOLE, ListRoom, useWindowed } from "./windowed";

declare global {
  var IS_REACT_ACT_ENVIRONMENT: boolean;
}

/** A row's height here: jsdom lays nothing out, so the estimate is all there is. */
const ROW = 50;

function List({ count, name = "test-list" }: { count: number; name?: string }) {
  const rows = useWindowed<HTMLUListElement>({
    name,
    count,
    estimate: ROW,
    overscan: 2,
  });
  return (
    <ul ref={rows.list} {...rows.focus}>
      {rows.entries.map((entry) =>
        entry.kind === "room" ? (
          <ListRoom key={entry.key} height={entry.height} />
        ) : (
          <li
            key={entry.index}
            {...rows.item(entry)}
            aria-posinset={rows.windowed ? entry.index + 1 : undefined}
          >
            <button type="button">item {entry.index}</button>
          </li>
        ),
      )}
    </ul>
  );
}

describe("useWindowed", () => {
  let host: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    globalThis.IS_REACT_ACT_ENVIRONMENT = true;
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);
  });

  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });

  const items = () => [...host.querySelectorAll("li:not([aria-hidden])")];
  const rooms = () =>
    [...host.querySelectorAll<HTMLElement>("li[aria-hidden]")].map((room) =>
      Number.parseFloat(room.style.height),
    );

  it("draws a short list whole, with nothing standing in for a row", () => {
    act(() => root.render(<List count={DRAWN_WHOLE} />));
    expect(items()).toHaveLength(DRAWN_WHOLE);
    expect(rooms()).toEqual([]);
    // Nothing is measured, and no item has to say where it is.
    expect(host.querySelector("[data-index]")).toBeNull();
    expect(host.querySelector("[aria-posinset]")).toBeNull();
  });

  it("draws the rows in the window and leaves room for the rest", () => {
    const count = 2000;
    act(() => root.render(<List count={count} />));
    const drawn = items();
    // The window is jsdom's 768 pixels: sixteen rows, and two more beyond.
    expect(drawn.length).toBeGreaterThan(0);
    expect(drawn.length).toBeLessThan(DRAWN_WHOLE);
    expect(drawn[0].textContent).toBe("item 0");
    expect(drawn[0].getAttribute("aria-posinset")).toBe("1");
    // The rows drawn and the room after them are the height of all of them.
    expect(rooms()).toEqual([(count - drawn.length) * ROW]);
  });

  it("measures each row by its first item", () => {
    act(() => root.render(<List count={500} />));
    const measured = [...host.querySelectorAll("[data-index]")];
    expect(measured.length).toBe(items().length);
    expect(measured[3].getAttribute("data-index")).toBe("3");
    expect(measured[3].getAttribute("data-row")).toBe("3");
  });

  it("draws again whole once the list is short enough", () => {
    act(() => root.render(<List count={2000} />));
    expect(rooms()).toHaveLength(1);
    act(() => root.render(<List count={3} />));
    expect(items()).toHaveLength(3);
    expect(rooms()).toEqual([]);
  });
});
