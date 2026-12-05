import { useT } from "../../i18n";
import type { NodeKind } from "../../lib/api/flows";
import type { MissedChoice, Rule } from "../../lib/api/schedule";
import {
  formOf,
  nextText,
  type RuleForm,
  ruleOf,
} from "../../lib/scheduleRule";
import { useNextTime } from "../../lib/useNextTime";
import { FieldRow } from "../../ui/FieldRow";
import { RuleEditor } from "../../ui/RuleEditor";

/**
 * A 定時 trigger's settings (wiki 17 FR-sch-1, 2): the same 「什麼時候」 as
 * the 「＋ 排程」 form, and the next time it runs.
 */
export function TimedFields({
  rule,
  missed,
  patch,
}: {
  rule: Rule;
  missed: MissedChoice;
  patch: (p: Partial<NodeKind>) => void;
}) {
  const t = useT();
  const form = formOf(rule, Date.now());
  const { next, wrong } = useNextTime(rule);
  const set = (p: Partial<RuleForm>) =>
    patch({ rule: ruleOf({ ...form, ...p }) });
  return (
    <>
      <FieldRow label={t("flows.scheduleWhen")} stacked>
        <RuleEditor
          value={form}
          set={set}
          missed={missed}
          setMissed={(m) => patch({ missed: m })}
        />
      </FieldRow>
      <p className={wrong ? "ui-field-error" : "sub"} aria-live="polite">
        {wrong ||
          (next === null
            ? ""
            : t("schedule.form.next", { when: nextText(next, t) }))}
      </p>
    </>
  );
}
