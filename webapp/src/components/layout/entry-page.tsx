import type { ReactNode } from "react";

import { Wordmark } from "./wordmark";

/**
 * The frame of a page outside the signed-in shell: sign-in and its provider's
 * pages, a share link, the tracks kept for offline, an address that leads
 * nowhere. No rail, no player and no session behind any of them, so the frame
 * asks the server for nothing but the logo.
 */
export function EntryPage({ children }: { children: ReactNode }) {
  return (
    <main className="entry">
      <div className="entry-brand">
        <Wordmark label="WaveFlow" />
      </div>
      {children}
    </main>
  );
}

/**
 * The night these pages are set in: three swells under a moon, in the theme's
 * own accent, drawn by the stylesheet. Dark whichever theme is on, so what is
 * written over it is always light.
 *
 * `still` is water with nothing moving it, for a page that has nothing to
 * play.
 */
export function EntryScene({
  still = false,
  className,
  children,
}: {
  still?: boolean;
  className?: string;
  children: ReactNode;
}) {
  return (
    <div
      className={`entry-scene${className ? ` ${className}` : ""}`}
      data-still={still || undefined}
    >
      <div className="entry-swells" aria-hidden="true">
        <i />
        <i />
        <i />
      </div>
      {children}
    </div>
  );
}
