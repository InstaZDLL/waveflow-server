import { useState } from "react";

import { serverUrl } from "../../api";

/** The two files of the horizontal logo, by the background each is drawn for. */
const FILES = {
  light: "/brand/waveflow-logo-horizontal-color.svg",
  dark: "/brand/waveflow-logo-horizontal-dark.svg",
} as const;

/**
 * The horizontal logo, the brand guide's primary version, from the logo kit
 * unchanged: its wordmark is Inter outlined, which the guide asks for instead
 * of the name typed in an interface face. Two files, because the guide gives
 * one per background — the colour version on light, the dark one (mint and
 * white) on dark — and the theme is the reader's preference, not the system's,
 * so no `<picture>` media query can choose. Both are in the document and the
 * stylesheet shows the one that matches the root's `dark` class, which
 * `applyTheme` sets before the first render: nothing swaps after paint.
 *
 * `label` names it where nothing around it does. Without one it is
 * decoration, as in the rail, whose link already carries the name.
 *
 * The name is typed after all when a file will not load, in the place of that
 * file alone: the other may be the one on show. The pages kept for offline
 * listening open with no server to ask, and a browser that never drew the
 * logo online has no copy of it.
 */
export function Wordmark({ label }: { label?: string }) {
  const [missing, setMissing] = useState({ light: false, dark: false });
  return (["light", "dark"] as const).map((background) =>
    missing[background] ? (
      <span
        key={background}
        className={`brand-name brand-logo-${background}`}
        aria-hidden={label ? undefined : true}
      >
        {label ?? "WaveFlow"}
      </span>
    ) : (
      <img
        key={background}
        className={`brand-logo brand-logo-${background}`}
        src={serverUrl(FILES[background])}
        alt={label ?? ""}
        aria-hidden={label ? undefined : true}
        width={131}
        height={32}
        onError={() =>
          setMissing((known) => ({ ...known, [background]: true }))
        }
      />
    ),
  );
}
