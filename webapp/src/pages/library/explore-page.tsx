// Explore: the places the rail no longer lists, as tiles.
import { Link } from "@tanstack/react-router";

import { Icon, type IconName } from "../../components/layout/icons";
import { PageHeader } from "../../components/layout/page-shell";
import { type TranslationKey, useI18n } from "../../state/i18n";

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
    | "/offline";
  labelKey: TranslationKey;
  icon: IconName;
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
];

export function ExplorePage() {
  const { t } = useI18n();
  return (
    <section>
      <PageHeader title={t("nav.explore")} detail={t("explore.detail")} />
      <ul className="explore-grid">
        {EXPLORE_PLACES.map((place) => (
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
