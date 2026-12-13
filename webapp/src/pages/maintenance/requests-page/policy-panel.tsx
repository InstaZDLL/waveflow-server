// Maintenance › Requests › what happens to a new request of each kind
// (RFC-033 decision 4): off, approved one by one, or queued at once.

import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useId, useState } from "react";

import {
  type JobPolicy,
  type JobPolicyValue,
  putJobPolicies,
  sessionGeneration,
} from "../../../api";
import {
  jobPoliciesQuery,
  requestCapabilitiesQuery,
} from "../../../api/queries";
import { type TranslationKey, useI18n } from "../../../state/i18n";

/** The kinds this screen offers: the one this release of the server does. */
const KINDS: { kind: string; labelKey: TranslationKey }[] = [
  { kind: "acquire.release", labelKey: "jobs.kind.release" },
];

const CHOICES: { value: JobPolicyValue; labelKey: TranslationKey }[] = [
  { value: "off", labelKey: "jobs.policy.off" },
  { value: "manual", labelKey: "jobs.policy.manual" },
  { value: "auto", labelKey: "jobs.policy.auto" },
];

export function PolicyPanel({ libraryId }: { libraryId: string }) {
  const { t } = useI18n();
  const client = useQueryClient();
  const { data: policies, error } = useQuery(jobPoliciesQuery(libraryId));
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const heading = useId();

  async function choose(kind: string, policy: JobPolicyValue) {
    setBusy(true);
    setFailed(false);
    try {
      // The server answers every policy of the library: what it says is what
      // is shown, whatever a reading asked before this change brings back.
      const generation = sessionGeneration;
      const saved = await putJobPolicies(libraryId, [{ kind, policy }]);
      // Signed out, and somebody else in, while the server answered: the
      // answer was the account's that is gone, and the cache is the other's.
      if (generation !== sessionGeneration) return;
      const key = jobPoliciesQuery(libraryId).queryKey;
      await client.cancelQueries({ queryKey: key });
      if (generation !== sessionGeneration) return;
      client.setQueryData<JobPolicy[]>(key, saved);
      // And the server is read again: an answer says what was true when it
      // was written, and two changes can be answered out of their order,
      // one of them asked from this panel before it was last put up.
      void client.invalidateQueries({ queryKey: key });
      // What the library offers its members follows from its policy: the
      // rail and the search page read it again.
      // A reading still on its way is given up first: it was asked before
      // the change, and where it is the first one an invalidation would
      // wait for its answer and keep it.
      const offers = requestCapabilitiesQuery().queryKey;
      await client.cancelQueries({ queryKey: offers });
      if (generation !== sessionGeneration) return;
      void client.invalidateQueries({ queryKey: offers });
    } catch {
      setFailed(true);
    } finally {
      setBusy(false);
    }
  }

  return (
    <article className="admin-panel job-policies" aria-labelledby={heading}>
      <h3 id={heading}>{t("jobs.policy.title")}</h3>
      <p className="muted">{t("jobs.policy.detail")}</p>
      {policies ? (
        <ul className="list resource-list">
          {KINDS.map(({ kind, labelKey }) => {
            // A kind the server lists nothing for is off, as it starts.
            const current =
              policies.find((policy) => policy.kind === kind)?.policy ?? "off";
            return (
              <li key={kind}>
                <div>
                  <strong>{t(labelKey)}</strong>
                </div>
                <select
                  value={current}
                  disabled={busy}
                  aria-label={t(labelKey)}
                  onChange={(event) =>
                    void choose(kind, event.target.value as JobPolicyValue)
                  }
                >
                  {CHOICES.map((choice) => (
                    <option key={choice.value} value={choice.value}>
                      {t(choice.labelKey)}
                    </option>
                  ))}
                </select>
              </li>
            );
          })}
        </ul>
      ) : error ? (
        <p className="error" role="alert">
          {t("common.loadError")}
        </p>
      ) : null}
      {failed ? (
        <p className="error" role="alert">
          {t("jobs.policy.error")}
        </p>
      ) : null}
    </article>
  );
}
