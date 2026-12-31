// Explore: the places the rail no longer lists, as tiles.
import { Link } from "@tanstack/react-router";

import { useManageEntries } from "../../app/manage-rail";
import { Icon, type IconName } from "../../components/layout/icons";
import { PageHeader } from "../../components/layout/page-shell";
import { type TranslationKey, useI18n } from "../../state/i18n";
import { useLibraryScope } from "../../state/library-scope";

/**
 * What the hub leads to, in the order it shows them: the ways into the
 * library first, then what is listened to beside it.
 *
 * Every one of them was a row of the rail, at the address it still has. The
 * rail keeps what is reached for many times a session; these are reached for
 * now and then, and a list of sixteen rows was what made it crowded.
 */
export const EXPLORE_PLACES: Array<{
  to:
    | "/genres"
    | "/folders"
    | "/history"
    | "/stats"
    | "/random"
    | "/playing"
    | "/radio"
    | "/podcasts"
    | "/offline"
    | "/maintenance/quality";
  labelKey: TranslationKey;
  icon: IconName;
  /**
   * A page of Manage every member of a library may read: a tile for those
   * who have no Manage to find it in.
   */
  managed?: true;
}> = [
  { to: "/genres", labelKey: "nav.genres", icon: "genres" },
  { to: "/folders", labelKey: "nav.folders", icon: "folder" },
  { to: "/random", labelKey: "nav.random", icon: "random" },
  { to: "/history", labelKey: "nav.history", icon: "history" },
  { to: "/stats", labelKey: "nav.stats", icon: "stats" },
  { to: "/playing", labelKey: "nav.playing", icon: "lyrics" },
  { to: "/radio", labelKey: "nav.radio", icon: "radio" },
  { to: "/podcasts", labelKey: "nav.podcasts", icon: "podcasts" },
  { to: "/offline", labelKey: "nav.offline", icon: "download" },
  {
    to: "/maintenance/quality",
    labelKey: "nav.quality",
    icon: "quality",
    managed: true,
  },
];

export function ExplorePage() {
  const { t } = useI18n();
  const { active } = useLibraryScope();
  const manages = useManageEntries().length > 0;
  const places = EXPLORE_PLACES.filter(
    (place) => !place.managed || (active !== null && !manages),
  );
  return (
    <section>
      <PageHeader title={t("nav.explore")} detail={t("explore.detail")} />
      <ul className="explore-grid">
        {places.map((place) => (
          <li key={place.to}>
            <Link to={place.to}>
              <span className="explore-icon">
                <Icon name={place.icon} size={22} />
              </span>
              <strong>{t(place.labelKey)}</strong>
            </Link>
          </li>
        ))}
      </ul>
    </section>
  );
}
