// Manage's own navigation: its rail beside the page, and on a phone, which
// has no rail, the same places as a row over the page.
import { Link, useLocation } from "@tanstack/react-router";
import { useEffect, useRef } from "react";

import { currentUser } from "../api";
import { Icon } from "../components/layout/icons";
import { useI18n } from "../state/i18n";
import { useLibraryScope } from "../state/library-scope";
import {
  MANAGE_GROUP_LABELS,
  MANAGE_GROUPS,
  type ManageEntry,
  manageEntries,
  matchedWhole,
} from "./manage-entries";

/** The places of Manage this account may use now; none hides the area. */
export function useManageEntries(): ManageEntry[] {
  const { active } = useLibraryScope();
  return manageEntries(active, currentUser()?.role);
}

/** The rail's list, in the frame and with the rows the music's rail has. */
export function ManageRail() {
  const { t } = useI18n();
  const entries = useManageEntries();
  const rail = useRef<HTMLDivElement>(null);
  const path = useLocation({ select: (location) => location.pathname });
  const shown = entries.length;
  // In a low window the last places are under the fold, and one of them may
  // be the page an address or the overview just opened.
  useEffect(() => {
    void path;
    void shown;
    const box = rail.current;
    const open = box?.querySelector('[aria-current="page"]');
    if (!box || !open) return;
    const [frame, row] = [
      box.getBoundingClientRect(),
      open.getBoundingClientRect(),
    ];
    if (row.bottom > frame.bottom) box.scrollTop += row.bottom - frame.bottom;
    else if (row.top < frame.top) box.scrollTop -= frame.top - row.top;
  }, [path, shown]);
  return (
    <div className="rail-scroll" ref={rail}>
      <nav
        className="primary-navigation manage-navigation"
        aria-label={t("manage.sections")}
      >
        {MANAGE_GROUPS.map((group) => {
          const listed = entries.filter((entry) => entry.group === group);
          if (listed.length === 0) return null;
          return (
            <div className="nav-group" data-group={group} key={group}>
              {group === "main" ? null : (
                <span className="nav-label">
                  {t(MANAGE_GROUP_LABELS[group])}
                </span>
              )}
              {listed.map((entry) => (
                <Link
                  key={entry.to}
                  to={entry.to}
                  activeOptions={{ exact: matchedWhole(entry.to) }}
                >
                  <Icon name={entry.icon} />
                  <span>{t(entry.labelKey)}</span>
                </Link>
              ))}
            </div>
          );
        })}
      </nav>
    </div>
  );
}

/**
 * The same places on a phone: one row that scrolls sideways, over the page.
 *
 * The open one is brought into view, since a row of thirteen starts at the
 * first and the page opened may be the last. The stylesheet draws it only
 * where the rail is not drawn, so there is one such navigation at a time.
 */
export function ManageStrip() {
  const { t } = useI18n();
  const entries = useManageEntries();
  const strip = useRef<HTMLElement>(null);
  const path = useLocation({ select: (location) => location.pathname });
  const shown = entries.length;
  useEffect(() => {
    void path;
    void shown;
    const row = strip.current;
    const open = row?.querySelector<HTMLElement>('[aria-current="page"]');
    // The row's own scroll, and not `scrollIntoView`, which would move the
    // page too.
    if (row && open) {
      row.scrollLeft =
        open.offsetLeft - (row.clientWidth - open.offsetWidth) / 2;
    }
  }, [path, shown]);
  if (shown === 0) return null;
  return (
    <nav className="manage-strip" aria-label={t("manage.sections")} ref={strip}>
      {entries.map((entry) => (
        <Link
          key={entry.to}
          to={entry.to}
          activeOptions={{ exact: matchedWhole(entry.to) }}
        >
          <Icon name={entry.icon} size={16} />
          <span>{t(entry.labelKey)}</span>
        </Link>
      ))}
    </nav>
  );
}
