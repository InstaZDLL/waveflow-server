// The rail's entries: their groups, labels, icons and addresses.
import type { IconName } from "../components/layout/icons";
import type { TranslationKey } from "../state/i18n";

/**
 * The rail's sections, in the order it shows them.
 *
 * `main` is what is reached for many times a session, and carries no label;
 * `library` is the catalogue's own listings. Everything reached for now and
 * then — genres, folders, statistics, radio, podcasts and the rest — is a
 * tile of the Explore page, which is what let the rail be a list with room
 * in it instead of sixteen rows.
 *
 * `phone` is drawn by the phone's bar and by nothing beside the rail: the
 * search is the top bar's field there, and what is playing is the player
 * bar's.
 *
 * Settings is in none of them. It sits in the rail's foot, where it stays in
 * view however long the rail above it grows.
 */
export const NAVIGATION_GROUPS = ["main", "library"] as const;
type NavigationGroup = (typeof NAVIGATION_GROUPS)[number] | "phone" | "footer";

export const GROUP_LABELS: Record<
  Exclude<NavigationGroup, "main" | "phone" | "footer">,
  TranslationKey
> = {
  library: "nav.group.library",
};

export const navigation: Array<{
  to:
    | "/"
    | "/explore"
    | "/albums"
    | "/artists"
    | "/songs"
    | "/maintenance"
    | "/search"
    | "/favourites"
    | "/my-requests"
    | "/playing"
    | "/playlists"
    | "/queue"
    | "/settings";
  labelKey: TranslationKey;
  icon: IconName;
  /**
   * Shown only when at least one of Maintenance's sections is this account's
   * to use in the active library; each keeps the rule its own entry had.
   */
  maintenance?: boolean;
  /**
   * Shown where a library the account belongs to takes requests that a
   * worker could fetch, and to an account that has asked for something
   * before: the page lists what was asked.
   */
  requests?: boolean;
  /** One of the six slots of the phone's bar. */
  primary?: boolean;
  /** The rail section it is filed under. */
  group: NavigationGroup;
}> = [
  {
    to: "/",
    labelKey: "nav.homePage",
    icon: "home",
    primary: true,
    group: "main",
  },
  { to: "/explore", labelKey: "nav.explore", icon: "explore", group: "main" },
  {
    to: "/search",
    labelKey: "nav.search",
    icon: "search",
    primary: true,
    group: "phone",
  },
  {
    to: "/playing",
    labelKey: "nav.playing",
    icon: "lyrics",
    primary: true,
    group: "phone",
  },
  {
    to: "/favourites",
    labelKey: "nav.favourites",
    icon: "heart",
    primary: true,
    group: "main",
  },
  {
    to: "/queue",
    labelKey: "nav.queue",
    icon: "queue",
    primary: true,
    group: "main",
  },
  { to: "/albums", labelKey: "nav.albums", icon: "albums", group: "library" },
  {
    to: "/artists",
    labelKey: "nav.artists",
    icon: "artists",
    group: "library",
  },
  { to: "/songs", labelKey: "nav.songs", icon: "songs", group: "library" },
  {
    to: "/playlists",
    labelKey: "nav.playlists",
    icon: "playlists",
    primary: true,
    group: "library",
  },
  {
    to: "/my-requests",
    labelKey: "requests.title",
    icon: "inbox",
    requests: true,
    group: "library",
  },
  // One entry where three were: "Needs attention", "Missing files" and
  // "Quality" are the sections of Maintenance, each behind its own rule.
  {
    to: "/maintenance",
    labelKey: "nav.maintenance",
    icon: "maintenance",
    maintenance: true,
    group: "library",
  },
  // One entry for everything about the account: the sections behind it
  // (shares, scrobbling, upload, administration) are the Settings page's own
  // menu, and each keeps its gate there.
  {
    to: "/settings",
    labelKey: "nav.settings",
    icon: "admin",
    group: "footer",
  },
];

export type NavigationTarget = (typeof navigation)[number]["to"];
