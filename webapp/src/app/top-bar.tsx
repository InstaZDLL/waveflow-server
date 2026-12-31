// The bar above the page: history, the search, the theme and the account.
import { useCanGoBack, useNavigate, useRouter } from "@tanstack/react-router";
import { useEffect, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";

import { currentUser } from "../api";
import { Icon } from "../components/layout/icons";
import { PopupMenu } from "../components/menus/popup-menu";
import { initial } from "../lib/initial";
import { useI18n } from "../state/i18n";
import { useThemePreference } from "../state/preferences";
import {
  drawnSearchField,
  SEARCH_FIELD,
  useSearchNeedle,
} from "../state/search-needle";
import { findTheme, themeForScheme } from "../styles/design-tokens";
import { useSignOut } from "./use-sign-out";

/** Whether the keyboard is an Apple one, which says Command where others say Control. */
function onApple(): boolean {
  return /Mac|iPhone|iPad/.test(navigator.platform);
}

/**
 * Back and forward through the pages visited, as the browser's own arrows
 * go: the client is often installed as an application, where there are none.
 *
 * Back is held when the router knows there is nothing behind. Forward cannot
 * be asked of the router, so it is left enabled, and does nothing at the end
 * of the history — as the browser's own does.
 */
function History() {
  const { t } = useI18n();
  const router = useRouter();
  const canGoBack = useCanGoBack();
  return (
    <div className="top-bar-history">
      <button
        type="button"
        className="icon-button"
        aria-label={t("nav.goBack")}
        disabled={!canGoBack}
        onClick={() => router.history.back()}
      >
        <Icon name="chevronLeft" size={18} />
      </button>
      <button
        type="button"
        className="icon-button"
        aria-label={t("nav.goForward")}
        onClick={() => router.history.forward()}
      >
        <Icon name="chevronRight" size={18} />
      </button>
    </div>
  );
}

/**
 * The search, from every page: the search page's own question, asked from
 * here. `Ctrl K`, or `⌘ K`, brings the keyboard to it.
 */
function SearchField() {
  const { t } = useI18n();
  const needle = useSearchNeedle();
  const navigate = useNavigate();

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (
        event.key.toLowerCase() !== "k" ||
        !(event.ctrlKey || event.metaKey) ||
        event.altKey ||
        event.shiftKey
      )
        return;
      event.preventDefault();
      const field = drawnSearchField();
      if (field) {
        field.focus();
        field.select();
        return;
      }
      // No field at this width: the search page draws one, and takes it.
      void navigate({ to: "/search" }).then(() => drawnSearchField()?.focus());
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [navigate]);

  return (
    <search>
      <form
        className="top-bar-search"
        onSubmit={(event) => {
          event.preventDefault();
          needle.submit();
        }}
      >
        <Icon name="search" size={18} />
        <input
          {...{ [SEARCH_FIELD]: "" }}
          value={needle.text}
          onChange={(event) => needle.setText(event.target.value)}
          placeholder={t("search.placeholder")}
          aria-label={t("search.query")}
          aria-keyshortcuts="Control+K Meta+K"
          autoComplete="off"
          spellCheck={false}
        />
        <kbd>{onApple() ? "⌘ K" : "Ctrl K"}</kbd>
      </form>
    </search>
  );
}

/**
 * Light or dark, in one press: the member of the chosen theme's family in
 * the other mode, as the desktop's sun and moon do. Which family, and
 * whether to follow the device, stay on the Settings page; a press here
 * stops following, since it says which mode is wanted.
 */
function ThemeToggle() {
  const { t } = useI18n();
  const { themeId, setThemeId, followSystem, setFollowSystem } =
    useThemePreference();
  const theme = findTheme(themeId);
  const dark = theme.mode === "dark";
  return (
    <button
      type="button"
      className="icon-button"
      aria-label={dark ? t("nav.themeToLight") : t("nav.themeToDark")}
      onClick={() => {
        if (followSystem) setFollowSystem(false);
        setThemeId(themeForScheme(theme, dark ? "light" : "dark").id);
      }}
    >
      <Icon name={dark ? "sun" : "moon"} size={18} />
    </button>
  );
}

/**
 * Who is signed in, and what belongs to the account: its settings and the
 * way out. A refused sign-out is said here, beside the button that asked.
 */
function AccountMenu() {
  const { t } = useI18n();
  const user = currentUser();
  const navigate = useNavigate();
  const { leave, refused } = useSignOut();
  const [at, setAt] = useState<{ x: number; y: number } | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menuId = useId();

  function toggle() {
    if (at) {
      setAt(null);
      return;
    }
    const box = button.current?.getBoundingClientRect();
    if (box) setAt({ x: box.right, y: box.bottom + 6 });
  }

  function close(refocus: boolean) {
    setAt(null);
    if (refocus) button.current?.focus();
  }

  return (
    <div className="top-bar-account">
      {refused ? (
        <small className="error" role="alert">
          {t("nav.signOutFailed")}
        </small>
      ) : null}
      <button
        ref={button}
        type="button"
        className="account-button"
        aria-expanded={at !== null}
        aria-controls={at ? menuId : undefined}
        onClick={toggle}
      >
        <span className="account-initial" aria-hidden="true">
          {initial(user?.username)}
        </span>
        {/* Named by what it shows, with what it is said first: the words on
            screen are then part of the name read out (WCAG 2.5.3). */}
        <span className="visually-hidden">{t("nav.account")}: </span>
        <span className="account-names">
          <strong>{user?.username}</strong> <small>{user?.role}</small>
        </span>
        <Icon name="chevronDown" size={16} />
      </button>
      {at
        ? createPortal(
            <PopupMenu
              id={menuId}
              className="account-menu"
              label={t("nav.account")}
              x={at.x}
              y={at.y}
              align="end"
              items={[
                {
                  key: "settings",
                  icon: "admin",
                  label: t("nav.settings"),
                  run: () => void navigate({ to: "/settings" }),
                },
                {
                  key: "sign-out",
                  icon: "logout",
                  label: t("nav.signOut"),
                  run: leave,
                },
              ]}
              onClose={close}
              anchor={button}
            />,
            document.body,
          )
        : null}
    </div>
  );
}

/**
 * The bar above the page, beside the rail. A phone keeps its own header.
 *
 * `wide` is the page's own width, for the pages that take more of a large
 * window: the bar's ends then stay over the page's edges.
 */
export function TopBar({ wide = false }: { wide?: boolean }) {
  return (
    <header className={wide ? "top-bar workspace" : "top-bar"}>
      <History />
      <SearchField />
      <div className="top-bar-end">
        <ThemeToggle />
        <AccountMenu />
      </div>
    </header>
  );
}
