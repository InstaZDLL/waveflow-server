// The sheet behind the phone bar's More slot: what the bar has no room for.
import { Link } from "@tanstack/react-router";
import type { MouseEvent, RefObject } from "react";

import type { SessionUser } from "../api";

import { Icon } from "../components/layout/icons";
import { useI18n } from "../state/i18n";
import type { NavigationTarget, navigation } from "./navigation-entries";

/**
 * What the seventh slot opens.
 *
 * A native `<dialog>` opened with `showModal`, because that is where the focus
 * trap, the Escape key and the inertness of the page behind come from. Writing
 * those by hand is how an accessibility gate starts failing, and this one is
 * measured — the suite runs axe over the sheet while it is open.
 *
 * Rendered only when there is something behind it: an account that may neither
 * upload nor administer still has six entries hidden, but a listing with
 * nothing in it would be a control that does nothing.
 */
export function MoreSheet({
  sheet,
  entries,
  managing,
  inManage,
  pendingTab,
  onNavigate,
  user,
  onSignOut,
  signOutRefused,
}: {
  sheet: RefObject<HTMLDialogElement | null>;
  entries: typeof navigation;
  /** A page of Manage is open, and the account has that area. */
  managing: boolean;
  /** One is open, whoever reads it: some sit under Settings' address. */
  inManage: boolean;
  pendingTab: NavigationTarget | null;
  onNavigate: (
    event: MouseEvent<HTMLAnchorElement>,
    to: NavigationTarget,
  ) => void;
  /** The account signed in, which the sheet names beside its way out. */
  user: SessionUser | null;
  onSignOut: () => void;
  /** The last sign-out was not confirmed by the server: the sheet says so. */
  signOutRefused: boolean;
}) {
  const { t } = useI18n();

  return (
    <>
      {/* `onClick` on the dialog itself catches the backdrop: a click landing
          on the element rather than on anything inside it is a click outside
          the sheet, which is the only thing the backdrop can be.

          The keyboard equivalent of dismissing by the backdrop is Escape, and
          `<dialog>` already answers it — which is the whole reason the element
          was chosen over a hand-built overlay. An `onKeyDown` here would
          duplicate a behaviour the platform provides, and a second closer is a
          second thing to get out of step. */}
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: dismissing by keyboard is Escape, which <dialog> handles natively */}
      <dialog
        ref={sheet}
        className="more-sheet"
        aria-label={t("nav.moreTitle")}
        onClick={(event) => {
          if (event.target === sheet.current) sheet.current?.close();
        }}
      >
        <header>
          <div>
            <h2>{t("nav.moreTitle")}</h2>
            <p className="muted">{t("nav.moreDetail")}</p>
          </div>
          <button
            type="button"
            aria-label={t("nav.moreClose")}
            onClick={() => sheet.current?.close()}
          >
            <Icon name="close" />
          </button>
        </header>
        <nav>
          {entries.map((item) => (
            <Link
              key={item.to}
              to={item.to}
              aria-busy={pendingTab === item.to}
              // Closed on the way out, not on arrival: the sheet would
              // otherwise stay open over the page it just navigated to.
              onClick={(event) => {
                onNavigate(event, item.to);
                if (
                  event.button === 0 &&
                  !event.metaKey &&
                  !event.ctrlKey &&
                  !event.shiftKey &&
                  !event.altKey
                ) {
                  sheet.current?.close();
                }
              }}
              activeOptions={{
                exact: item.to === "/" || (inManage && item.to === "/settings"),
              }}
              // Those two are Manage's, whatever their address says.
              {...(managing && item.to === "/maintenance"
                ? { "aria-current": "page", "data-status": "active" }
                : {})}
            >
              <Icon name={item.icon} />
              <span>{t(item.labelKey)}</span>
            </Link>
          ))}
        </nav>
        {/* The account and the way out of it. On a phone the sidebar's footer
            is not drawn, and this sheet is the only place left for them: with
            neither, a browser signed in with the wrong account could not be
            signed out short of clearing the site's cookies. */}
        <footer>
          <div className="account-chip">
            <span aria-hidden="true">
              {user?.username.slice(0, 1).toUpperCase()}
            </span>
            <div>
              <strong>{user?.username}</strong>
              <small>{user?.role}</small>
            </div>
          </div>
          <button
            type="button"
            className="nav-action"
            // The sheet stays open: a sign-out that goes through takes the
            // whole shell away with it, and one that does not is said here.
            onClick={onSignOut}
          >
            <Icon name="logout" />
            {t("nav.signOut")}
          </button>
          {signOutRefused ? (
            <small className="error" role="alert">
              {t("nav.signOutFailed")}
            </small>
          ) : null}
        </footer>
      </dialog>
    </>
  );
}
