// The overview's panel on the server, for its administrators: a line per
// page of the group, with the one thing worth knowing before opening it.

import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import {
  administrationQuery,
  nowPlayingQuery,
  transcodeStatusQuery,
  updateStatusQuery,
  workersQuery,
} from "../../../api/queries";
import type { ManageEntry } from "../../../app/manage-entries";
import { transcodeLoad } from "../../../lib/transcoding";
import { useI18n } from "../../../state/i18n";
import { LOAD_BADGE } from "../../manage/server-pages/activity";

export function ServerPanel() {
  const { t, locale } = useI18n();
  const { data: administration } = useQuery(administrationQuery());
  const { data: playing } = useQuery(nowPlayingQuery());
  const { data: transcoding } = useQuery(transcodeStatusQuery());
  const { data: update } = useQuery(updateStatusQuery());
  const { data: registry } = useQuery(workersQuery());
  const number = new Intl.NumberFormat(locale);

  // A line whose reading has not come, or did not, keeps its link and a dash.
  const lines: Array<{
    key: string;
    to: ManageEntry["to"];
    label: string;
    value: string | undefined;
  }> = [
    {
      key: "libraries",
      to: "/settings/admin",
      label: t("admin.libraries"),
      value: administration && number.format(administration[0].length),
    },
    {
      key: "accounts",
      to: "/settings/admin/accounts",
      label: t("admin.accounts"),
      value: administration && number.format(administration[1].length),
    },
    {
      key: "playing",
      to: "/settings/admin/activity",
      label: t("admin.nowPlaying"),
      value: playing && number.format(playing.length),
    },
    {
      key: "transcoding",
      to: "/settings/admin/activity",
      label: t("admin.transcoding"),
      value: transcoding && t(LOAD_BADGE[transcodeLoad(transcoding)].label),
    },
    {
      key: "updates",
      to: "/settings/admin/updates",
      label: t("update.panel"),
      value:
        update &&
        (update.latest && update.update_available
          ? t("update.available", { version: update.latest.version })
          : update.current),
    },
    {
      key: "workers",
      to: "/settings/admin/workers",
      label: t("workers.panel"),
      value: registry && number.format(registry.workers.length),
    },
  ];

  return (
    <article className="admin-panel overview-server">
      <h3>{t("nav.group.server")}</h3>
      <ul className="overview-lines">
        {lines.map((line) => (
          <li key={line.key}>
            <Link to={line.to}>
              <span>{line.label}</span>
              <span className="overview-value">{line.value ?? "–"}</span>
            </Link>
          </li>
        ))}
      </ul>
    </article>
  );
}
