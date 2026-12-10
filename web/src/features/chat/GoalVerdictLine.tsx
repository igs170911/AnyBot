import { t, useT } from "../../i18n";
import type { GoalVerdict } from "../../lib/generated/api";
import { type Status, StatusPill } from "../../ui/StatusPill";

/** What the pill says and how it looks for a verdict. */
export function verdictPill(v: GoalVerdict): { status: Status; label: string } {
  if (v.unclear)
    return { status: "untested", label: t("chat.verdict.unclear") };
  if (v.passed)
    return {
      status: "ok",
      label:
        v.round > 1
          ? t("chat.verdict.passedRound", { n: v.round })
          : t("chat.verdict.passed"),
    };
  if (v.needs_person)
    return { status: "wait", label: t("chat.verdict.person") };
  return { status: "error", label: t("chat.verdict.failed") };
}

/** One line under an answer: what the independent check of the goal (or of /check) decided, and what is missing. */
export function GoalVerdictLine({ verdict }: { verdict?: GoalVerdict | null }) {
  useT();
  if (!verdict) return null;
  const pill = verdictPill(verdict);
  const gaps = verdict.passed ? [] : verdict.gaps;
  return (
    <div className="goal-verdict">
      <StatusPill status={pill.status}>{pill.label}</StatusPill>
      {gaps.length ? (
        <ul className="goal-verdict-gaps" aria-label={t("chat.verdict.gaps")}>
          {gaps.map((g) => (
            <li key={g}>{g}</li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
