// The brand, the rail and the phone's bar, and the tab switch that waits.
import {
  type QueryClient,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { type MouseEvent, useRef, useState } from "react";

import { currentUser, serverUrl } from "../api";
import {
  albumsQuery,
  artistsQuery,
  favoriteTracksQuery,
  hasRequestsQuery,
  ownApiTokensQuery,
  ownSubsonicCredentialQuery,
  playlistsQuery,
  requestCapabilitiesQuery,
  songsQuery,
} from "../api/queries";
import { Icon } from "../components/layout/icons";
import { useI18n } from "../state/i18n";
import { useLibraryScope } from "../state/library-scope";
import { useSearchNeedle } from "../state/search-needle";
import { isCurrentTab } from "./current-tab";
import { ManageRail, useManageEntries } from "./manage-rail";
import { MoreSheet } from "./more-sheet";
import {
  GROUP_LABELS,
  NAVIGATION_GROUPS,
  type NavigationTarget,
  navigation,
} from "./navigation-entries";
import { RailPlaylists } from "./rail-playlists";
import { useSignOut } from "./use-sign-out";

/**
 * How long a tab switch holds the current screen while the next one loads.
 *
 * Long enough that an ordinary answer arrives first and the switch shows no
 * skeleton; short enough that a server slow to answer leaves the visitor on
 * the screen they asked for, with its wait, rather than on the old one.
 */
const TAB_WAIT_MS = 1500;

/** Have the destination's first answer ready before replacing the current tab. */
async function prepareTab(
  to: NavigationTarget,
  scope: string | undefined,
  client: QueryClient,
): Promise<void> {
  switch (to) {
    case "/albums":
      await client.ensureQueryData(albumsQuery("alphabeticalByName", scope));
      break;
    case "/artists":
      await client.ensureQueryData(artistsQuery(scope));
      break;
    case "/songs":
      await client.ensureInfiniteQueryData(
        songsQuery("alphabeticalByName", scope),
      );
      break;
    case "/favourites":
      await client.ensureQueryData(favoriteTracksQuery());
      break;
    case "/playlists":
      await client.ensureQueryData(playlistsQuery());
      break;
    // The section the entry opens on, which is Account.
    case "/settings":
      await Promise.all([
        client.ensureQueryData(ownApiTokensQuery()),
        client.ensureQueryData(ownSubsonicCredentialQuery()),
      ]);
      break;
    // These screens draw their frame immediately or read state already held
    // by the player. They have no page-wide answer to wait for.
    case "/search":
    case "/playing":
    case "/queue":
    // Cards, each filled as its own count comes.
    case "/maintenance":
    // Several shelves, each drawn as its answer comes: there is no one
    // answer to wait for, and the slowest would hold the page for all.
    case "/":
    // Tiles, and nothing asked of the server.
    case "/explore":
      break;
  }
}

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
 * The name has to contain the words on screen, in order (WCAG 2.5.3, which
 * axe checks as `label-content-name-mismatch`): someone who says "click
 * WaveFlow server" to voice control must land on this link, and "WaveFlow
 * server, home" is what they would read off the logo and the label beside it.
 */
export function Brand() {
  const { t } = useI18n();
  return (
    <Link className="brand" to="/" aria-label={t("nav.home")}>
      <img
        className="brand-logo brand-logo-light"
        src={serverUrl("/brand/waveflow-logo-horizontal-color.svg")}
        alt=""
        aria-hidden="true"
        width={131}
        height={32}
      />
      <img
        className="brand-logo brand-logo-dark"
        src={serverUrl("/brand/waveflow-logo-horizontal-dark.svg")}
        alt=""
        aria-hidden="true"
        width={131}
        height={32}
      />
      <small>{t("nav.server")}</small>
    </Link>
  );
}

/**
 * Whether this account may see an entry at all.
 *
 * The flags are about authority and not about width, so they apply wherever
 * the entry is rendered — bar or sheet. `primary` is the separate question of
 * what fits on a phone.
 */
function permitted(
  item: (typeof navigation)[number],
  manages: boolean,
  requestsReached: boolean,
): boolean {
  if (item.requests) return requestsReached;
  return !item.manage || manages;
}

/**
 * A page the router can be sent back to: its route and what filled it, so
 * that a genre named with a slash or a percent sign is encoded by the router
 * as it was the first time.
 */
export type Place = { to: string; params: object; search: object };

export function Navigation({
  mobile = false,
  managing = false,
  inManage = false,
  music,
}: {
  mobile?: boolean;
  /** A page of Manage is open, whose rail this one gives its place to. */
  managing?: boolean;
  /** The same, whoever reads it: `managing` is for who has that rail. */
  inManage?: boolean;
  /** Where the music was left, for the way back out of Manage. */
  music: Place;
}) {
  const user = currentUser();
  // The phone's sheet is the way out where the top bar is not drawn; a
  // sign-out the server did not confirm is said there, beside its button.
  const { leave, refused: signOutRefused } = useSignOut();
  const { active } = useLibraryScope();
  const { t } = useI18n();
  const { drop: dropSearch } = useSearchNeedle();
  const client = useQueryClient();
  const navigate = useNavigate();
  const [pendingTab, setPendingTab] = useState<NavigationTarget | null>(null);
  const navigationAttempt = useRef(0);
  // "My requests" is in the rail where a library of the account's takes
  // requests, and for an account that has asked before, whose requests are
  // still theirs to follow once a library has stopped taking any. Neither
  // answered, or answered with an error, the entry stays out.
  const offered = useQuery(requestCapabilitiesQuery());
  const asked = useQuery(hasRequestsQuery());
  const requestsReached =
    asked.data === true ||
    (offered.data?.libraries.some((library) => library.job_kinds.length > 0) ??
      false);
  const manages = useManageEntries().length > 0;
  const visible = navigation.filter((item) =>
    permitted(item, manages, requestsReached),
  );
  // On a phone the bar holds the six things somebody reaches for while
  // listening. Everything else used to be reachable by typing its address and
  // by nothing else — the sidebar that carries it is `display: none` below
  // 820px — so the seventh slot opens the rest rather than promoting one of
  // it. Promoting one would have made the others more invisible by contrast.
  const overflow = mobile ? visible.filter((item) => !item.primary) : [];
  const sheet = useRef<HTMLDialogElement>(null);

  function openTab(event: MouseEvent<HTMLAnchorElement>, to: NavigationTarget) {
    // Leave modified and middle clicks to the link, so opening a new tab keeps
    // the browser's normal behaviour. Only an ordinary in-app tab switch waits.
    if (
      event.button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey ||
      event.defaultPrevented
    ) {
      return;
    }
    if (isCurrentTab(to)) {
      // A second click on the current tab cancels a destination still loading.
      // With nothing loading it is an ordinary link: it takes the tab back to
      // its plain address, `/playing?view=lyrics` to `/playing`.
      if (pendingTab === null) return;
      event.preventDefault();
      navigationAttempt.current += 1;
      setPendingTab(null);
      return;
    }
    event.preventDefault();
    // What was being typed in the search was for the page being left: its
    // pause ending while this destination loads would move the address, and
    // the move would be read below as the visitor having gone elsewhere.
    dropSearch();
    const attempt = ++navigationAttempt.current;
    const origin = window.location.pathname + window.location.search;
    setPendingTab(to);
    void (async () => {
      try {
        // Waited for, but not for ever: past the deadline the destination
        // shows its own wait, which says more than a busy tab does.
        await Promise.race([
          prepareTab(to, active?.id, client),
          new Promise((resolve) => setTimeout(resolve, TAB_WAIT_MS)),
        ]);
      } catch {
        // The destination owns its error state. Navigate to it even when its
        // first request fails, rather than leaving the old tab stuck as busy.
      }
      if (attempt !== navigationAttempt.current) return;
      setPendingTab(null);
      // The visitor moved on while this loaded — a link in the page, Back —
      // and that move is the later decision. Arriving now would undo it.
      if (window.location.pathname + window.location.search !== origin) return;
      await navigate({ to });
    })();
  }

  const entry = (item: (typeof navigation)[number], className?: string) => (
    <Link
      key={item.to}
      to={item.to}
      className={className}
      onClick={(event) => openTab(event, item.to)}
      aria-busy={pendingTab === item.to}
      aria-label={mobile ? t(item.labelKey) : undefined}
      // Settings is not exact: every section of the page is under it, and
      // the entry stays the current one in whichever is open. In Manage it
      // is: two of that area's addresses are under Settings', and neither is
      // a section of it.
      activeOptions={{
        exact: item.to === "/" || (inManage && item.to === "/settings"),
      }}
    >
      <Icon name={item.icon} />
      <span>{t(item.labelKey)}</span>
    </Link>
  );

  if (!mobile && managing) {
    return (
      <>
        <ManageRail />
        <div className="sidebar-footer">
          {visible
            .filter((item) => item.to === "/settings")
            .map((item) => entry(item, "nav-action"))}
          <Link
            to={music.to as "/"}
            params={music.params as never}
            search={music.search as never}
            className="nav-action"
            activeOptions={{ exact: true }}
          >
            <Icon name="back" />
            <span>{t("nav.backToMusic")}</span>
          </Link>
        </div>
      </>
    );
  }

  if (!mobile) {
    return (
      <>
        {/* One scroller for the destinations and the playlists under them:
            the destinations fit a laptop's window without it, and the
            playlists are what a shorter window scrolls to. */}
        <div className="rail-scroll">
          <nav className="primary-navigation">
            {NAVIGATION_GROUPS.map((group) => {
              const entries = visible.filter((item) => item.group === group);
              if (entries.length === 0) return null;
              return (
                <div className="nav-group" data-group={group} key={group}>
                  {group === "main" ? null : (
                    <span className="nav-label">{t(GROUP_LABELS[group])}</span>
                  )}
                  {entries.map((item) => entry(item))}
                </div>
              );
            })}
          </nav>
          <RailPlaylists />
        </div>
        {/* In the same component as the rail rather than in the shell, so a
            click on Settings and a click on a rail entry share one pending
            tab: the later one cancels the earlier, as two rail entries do.
            The account and the way out of it are the top bar's. */}
        <div className="sidebar-footer">
          {visible
            .filter((item) => item.group === "footer")
            .map((item) => entry(item, "nav-action"))}
        </div>
      </>
    );
  }

  return (
    <>
      <nav className="mobile-navigation">
        {visible.filter((item) => item.primary).map((item) => entry(item))}
        {overflow.length > 0 ? (
          <button
            type="button"
            className="more-button"
            aria-label={t("nav.more")}
            onClick={() => sheet.current?.showModal()}
          >
            <Icon name="more" />
            <span>{t("nav.more")}</span>
          </button>
        ) : null}
      </nav>
      {/* Beside the bar and not inside it. The sheet's own links would
          otherwise count as the bar's, and a closed `<dialog>` is
          `display: none` — so a test measuring how many rows the bar occupies
          would read a zero-sized child as sitting on the first one, and could
          not see a bar that had wrapped. */}
      {overflow.length > 0 ? (
        <MoreSheet
          sheet={sheet}
          entries={overflow}
          managing={managing}
          inManage={inManage}
          pendingTab={pendingTab}
          onNavigate={openTab}
          user={user}
          onSignOut={leave}
          signOutRefused={signOutRefused}
        />
      ) : null}
    </>
  );
}
