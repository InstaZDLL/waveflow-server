import { Link } from "@tanstack/react-router";

import { EntryPage, EntryScene } from "../../components/layout/entry-page";
import { useI18n } from "../../state/i18n";

export function NotFoundPage() {
  const { t } = useI18n();
  return (
    <EntryPage>
      <EntryScene still>
        <section className="entry-card">
          <h1>{t("notFound.title")}</h1>
          <p className="muted">{t("notFound.detail")}</p>
          <Link className="entry-action" to="/">
            {t("notFound.back")}
          </Link>
        </section>
        <p className="entry-code" aria-hidden="true">
          404
        </p>
      </EntryScene>
    </EntryPage>
  );
}
