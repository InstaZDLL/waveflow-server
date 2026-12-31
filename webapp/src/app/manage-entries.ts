// What Manage holds: its groups, its places, and who may use each of them.
import type { Library } from "../api";
import type { IconName } from "../components/layout/icons";
import type { TranslationKey } from "../state/i18n";
import {
  mayCorrectTracks,
  mayManageMissing,
  mayUploadTo,
} from "../state/library-scope";

type ManageGroup = "main" | "maintenance" | "server";

export const MANAGE_GROUPS: ManageGroup[] = ["main", "maintenance", "server"];

export const MANAGE_GROUP_LABELS: Record<
  Exclude<ManageGroup, "main">,
  TranslationKey
> = {
  maintenance: "nav.maintenance",
  server: "nav.group.server",
};

export type ManageEntry = {
  to:
    | "/maintenance"
    | "/maintenance/attention"
    | "/maintenance/missing"
    | "/maintenance/quality"
    | "/maintenance/duplicates"
    | "/maintenance/requests"
    | "/maintenance/musicbrainz"
    | "/settings/upload"
    | "/settings/admin"
    | "/settings/admin/accounts"
    | "/settings/admin/activity"
    | "/settings/admin/updates"
    | "/settings/admin/workers";
  labelKey: TranslationKey;
  icon: IconName;
  group: ManageGroup;
  /** Whether this account may use the place, in the active library. */
  visible: (library: Library | undefined, role: string | undefined) => boolean;
  /**
   * Not a reason of its own to offer Manage: every member reads the quality
   * of the files, and the overview only sums the others up.
   */
  aside?: true;
};

const administers = (_library: Library | undefined, role: string | undefined) =>
  role === "admin";

/**
 * Every place of Manage, in the order its rail lists them.
 *
 * The addresses are the ones these pages had under Maintenance and under
 * Settings: they are bookmarked and named in the guides, and the area is a
 * rail over them, not a prefix. The gates hide what an account cannot use;
 * the routes still answer, and say why, when reached by their address.
 */
const ENTRIES: ManageEntry[] = [
  {
    to: "/maintenance",
    labelKey: "manage.overview",
    icon: "explore",
    group: "main",
    visible: () => true,
    aside: true,
  },
  {
    to: "/settings/upload",
    labelKey: "nav.upload",
    icon: "upload",
    group: "main",
    visible: (library) => mayUploadTo(library),
  },
  // Nothing on it is a listener's to decide (RFC-015).
  {
    to: "/maintenance/attention",
    labelKey: "nav.attention",
    icon: "attention",
    group: "maintenance",
    visible: (library) => mayCorrectTracks(library),
  },
  // The library's owners and managers, and administrators whatever their
  // role in it (RFC-021).
  {
    to: "/maintenance/missing",
    labelKey: "nav.missing",
    icon: "missing",
    group: "maintenance",
    visible: (library, role) => mayManageMissing(library, role),
  },
  // Every member reads the quality of the files (RFC-016).
  {
    to: "/maintenance/quality",
    labelKey: "nav.quality",
    icon: "quality",
    group: "maintenance",
    visible: (library) => library !== undefined,
    aside: true,
  },
  // The tracks with more than one file, and which one is shown, are the
  // library's owners' and managers' (RFC-036 decision 8).
  {
    to: "/maintenance/duplicates",
    labelKey: "nav.duplicates",
    icon: "duplicates",
    group: "maintenance",
    visible: (library) => mayCorrectTracks(library),
  },
  // What members ask the library for is its owners' and managers' to decide
  // (RFC-033).
  {
    to: "/maintenance/requests",
    labelKey: "nav.requests",
    icon: "inbox",
    group: "maintenance",
    visible: (library) => mayCorrectTracks(library),
  },
  // What a match fills shows to every member; deciding it is its owners'
  // and managers' (RFC-032).
  {
    to: "/maintenance/musicbrainz",
    labelKey: "nav.musicbrainz",
    icon: "albums",
    group: "maintenance",
    visible: (library) => mayCorrectTracks(library),
  },
  {
    to: "/settings/admin",
    labelKey: "admin.libraries",
    icon: "database",
    group: "server",
    visible: administers,
  },
  {
    to: "/settings/admin/accounts",
    labelKey: "admin.accounts",
    icon: "accounts",
    group: "server",
    visible: administers,
  },
  {
    to: "/settings/admin/activity",
    labelKey: "nav.activity",
    icon: "activity",
    group: "server",
    visible: administers,
  },
  {
    to: "/settings/admin/updates",
    labelKey: "update.panel",
    icon: "update",
    group: "server",
    visible: administers,
  },
  {
    to: "/settings/admin/workers",
    labelKey: "workers.panel",
    icon: "worker",
    group: "server",
    visible: administers,
  },
];

/** The two addresses other places sit under, matched whole or not at all. */
export function matchedWhole(to: ManageEntry["to"]): boolean {
  return to === "/maintenance" || to === "/settings/admin";
}

/**
 * The places this account may use in this library.
 *
 * None for an account that manages nothing: a listener sees a music player,
 * with no server furniture in it. What they may still read, the quality of
 * the files, is a tile of Explore for them.
 */
export function manageEntries(
  library: Library | null | undefined,
  role: string | undefined,
): ManageEntry[] {
  const allowed = ENTRIES.filter((entry) =>
    entry.visible(library ?? undefined, role),
  );
  return allowed.some((entry) => !entry.aside) ? allowed : [];
}
