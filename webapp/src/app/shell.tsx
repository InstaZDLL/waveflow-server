// The root frame, and the signed-in shell: rail, top bar, page and player.
import { Outlet, useLocation, useMatches } from "@tanstack/react-router";
import { useEffect } from "react";

import { CoverLight } from "../components/artwork/cover-light";
import { Waiting } from "../components/layout/page-shell";
import { dismissSplash } from "../lib/splash";
import { PlayerBar, PlayerProvider } from "../player/player";
import { useI18n } from "../state/i18n";
import {
  LibraryPicker,
  LibraryScopeProvider,
  useLibraryScope,
} from "../state/library-scope";
import { SearchNeedleProvider } from "../state/search-needle";
import { LibraryFeed } from "./library-feed";
import { Brand, Navigation } from "./navigation";
import { NoLibrary } from "./no-library";
import { TopBar } from "./top-bar";
import { UpdateNotice } from "./update-notice";

/**
 * Takes the first-load screen away once the application has committed a
 * screen of its own.
 *
 * Renders nothing. An effect runs after the commit it belongs to, so by the
 * time this fires the router has put either the sign-in page or the shell in
 * the document — which is what the splash was covering.
 *
 * **Inside the router's root component**, so the commit this effect belongs
 * to is the one that put a screen in the document. As a sibling of
 * `RouterProvider` it fired on the first commit of the tree, which the
 * router need not have filled yet — the 300ms floor hid that, and a floor
 * hiding an ordering is weaker than an ordering that is right.
 *
 * Not in `loginRoute` and `authedRoute` instead, which was the other
 * suggestion: `notFoundComponent` belongs to the root and renders inside
 * neither, so an unknown address on a first visit would have kept the mark
 * until the ten-second ceiling.
 *
 * **Not on the scope being ready** either, which would hold the mark over the
 * one round trip the shell still waits on. That wait has `Waiting` already,
 * with `role="status"`, and is usually finished inside the floor. Covering
 * it with the mark would mean the screen outliving a failure it cannot
 * describe.
 */
function SplashGate() {
  useEffect(() => {
    dismissSplash();
  }, []);
  return null;
}

/**
 * Holds the catalogue back until the active library is known. One round trip,
 * and it buys the guarantee that no screen renders the whole catalogue before
 * narrowing to one library — which is what the unscoped first request did.
 */
function ScopedOutlet() {
  const { ready, listed, libraries } = useLibraryScope();
  // Settings stays reachable with no library: it is where one is registered,
  // and where an account's own settings live whatever it may read. So do the
  // pages that read no library at all, radio and podcasts.
  const settings = useLocation({
    select: (location) => location.pathname.startsWith("/settings"),
  });
  const libraryFree = useMatches({
    select: (matches) =>
      matches.some((match) => match.staticData.libraryFree === true),
  });
  // Announced rather than blank: a screen reader on an empty `main` has
  // nothing to say, and the wait is a round trip the visitor did not ask for.
  if (!ready) return <Waiting />;
  // Only a list received empty: one that could not be had says nothing about
  // the account, and the screens fall back to unscoped as they did.
  if (listed && libraries.length === 0 && !settings && !libraryFree)
    return <NoLibrary />;
  return <Outlet />;
}

/** Compose the authenticated desktop and mobile application chrome. */
export function Shell() {
  const { t } = useI18n();
  // Read from the routes rather than set by each page, so the width holds
  // while a page is still loading and the hub's sections share it.
  const workspace = useMatches({
    select: (matches) =>
      matches.some((match) => match.staticData.layout === "workspace"),
  });
  return (
    <LibraryScopeProvider>
      <PlayerProvider>
        <SearchNeedleProvider>
          <CoverLight />
          <LibraryFeed />
          <a className="skip-link" href="#main-content">
            {t("nav.skip")}
          </a>
          <div className="shell">
            <aside className="sidebar">
              <Brand />
              <LibraryPicker />
              {/* The rail and, in its foot, the Settings entry. Who is signed
                in and the way out are the top bar's; which theme and which
                language are the Settings page's, and the top bar keeps only
                the press that flips light and dark. */}
              <Navigation />
            </aside>
            <TopBar wide={workspace} />
            <header className="mobile-header">
              <Brand />
              <LibraryPicker />
            </header>
            <main
              id="main-content"
              tabIndex={-1}
              className={workspace ? "workspace" : undefined}
            >
              <ScopedOutlet />
            </main>
            <Navigation mobile />
            <PlayerBar />
          </div>
          <UpdateNotice />
        </SearchNeedleProvider>
      </PlayerProvider>
    </LibraryScopeProvider>
  );
}

/**
 * Everything every route sits inside: the outlet, and the one effect that
 * takes the first-load screen away.
 */
export function RootFrame() {
  return (
    <>
      <SplashGate />
      <Outlet />
    </>
  );
}
