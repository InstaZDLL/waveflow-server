import { Link, Outlet } from "@tanstack/react-router";

import { SourceOffer } from "../../components/layout/source-offer";
import { type TranslationKey, useI18n } from "../../state/i18n";

/**
 * Settings, as one place with sections.
 *
 * What is the account's own: its access, its playback, its scrobbling and its
 * shares, one entry of the rail and a section menu over whichever is open.
 * What is the server's or a library's, uploads and administration included,
 * is Manage's.
 *
 * **Links, not ARIA tabs.** Each section is its own route, so it can be
 * bookmarked, opened in a new tab and walked back from; a tab widget would
 * promise arrow-key switching inside one page, which is not what happens. The
 * open section is marked by the router's `aria-current="page"`, and the
 * styling reads that rather than a class kept in step with it.
 *
 * **One list for every width.** A row of tabs on a desktop; on a phone the
 * same links wrap into a list two to a row (see the stylesheet). A `<select>`
 * that navigated on change was the other way to fit it, and it would move
 * the page under someone who is only arrowing through the options.
 */

type Section = {
  to:
    | "/settings"
    | "/settings/playback"
    | "/settings/scrobbling"
    | "/settings/shares";
  labelKey: TranslationKey;
};

const SECTIONS: Section[] = [
  { to: "/settings", labelKey: "settings.section.account" },
  { to: "/settings/playback", labelKey: "settings.playback" },
  { to: "/settings/scrobbling", labelKey: "nav.scrobbling" },
  { to: "/settings/shares", labelKey: "nav.shares" },
];

export function SettingsSections() {
  const { t } = useI18n();
  return (
    <nav className="section-menu" aria-label={t("settings.sections")}>
      {SECTIONS.map((section) => (
        <Link
          key={section.to}
          to={section.to}
          className="section-menu-link"
          // Account is `/settings` itself, which every other section sits
          // under: matched loosely, it would be current everywhere.
          activeOptions={{ exact: section.to === "/settings" }}
        >
          {t(section.labelKey)}
        </Link>
      ))}
    </nav>
  );
}

/**
 * The frame every section is drawn in: the menu, the section, then the
 * server's offer of its own source, which every section shares.
 */
export function SettingsHub() {
  return (
    <>
      <SettingsSections />
      <Outlet />
      <SourceOffer />
    </>
  );
}
