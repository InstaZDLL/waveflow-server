import { Link } from "@tanstack/react-router";

import { type FiledFolder, UNFILED } from "../../../api";
import { useI18n } from "../../../state/i18n";

/** Where `?folder=` points: the root, To sort, or a folder by id. */
export const folderLink = (target: string) => ({
  to: "/folders" as const,
  search: { folder: target },
});

/**
 * The path from the root to the folder open: Folders, then To sort or each
 * folder down to this one, the last marked as the page.
 */
export function FolderCrumbs({
  folder,
  trail,
}: {
  folder: string;
  trail: FiledFolder[];
}) {
  const { t } = useI18n();
  return (
    <nav className="folder-crumbs" aria-label={t("folders.where")}>
      <ol>
        <li>
          <Link
            {...folderLink("")}
            aria-current={folder === "" ? "page" : undefined}
          >
            {t("nav.folders")}
          </Link>
        </li>
        {folder === UNFILED ? (
          <li>
            <Link {...folderLink(UNFILED)} aria-current="page">
              {t("filed.unfiled")}
            </Link>
          </li>
        ) : null}
        {trail.map((entry, index) => (
          <li key={entry.id}>
            <Link
              {...folderLink(entry.id)}
              aria-current={index === trail.length - 1 ? "page" : undefined}
            >
              {entry.name}
            </Link>
          </li>
        ))}
      </ol>
    </nav>
  );
}
