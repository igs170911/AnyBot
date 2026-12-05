import { useState } from "react";
import { useT } from "../i18n";
import { newRuleForm, type RuleForm } from "../lib/scheduleRule";
import { AutomationTabs } from "./AutomationTabs";
import { DayToggles } from "./DayToggles";
import { EventChip, type EventKind } from "./EventChip";
import { RuleEditor } from "./RuleEditor";

const KINDS: EventKind[] = [
  "done",
  "failed",
  "stopped",
  "running",
  "planned",
  "paused",
  "missed",
];

/** The `#/design` samples of the calendar: an entry in each state, the day picker. */
export function DesignSchedule() {
  const t = useT();
  const [days, setDays] = useState(["mo", "th"]);
  const [rule, setRule] = useState<RuleForm>(() => newRuleForm(Date.now()));
  const wd = ["mo", "tu", "we", "th", "fr", "sa", "su"] as const;
  return (
    <section className="ds-card">
      <h2>{t("ui.design.calendar")}</h2>
      <AutomationTabs value="schedule" />
      <div className="ds-row">
        {KINDS.map((k) => (
          <span key={k} style={{ width: 120 }}>
            <EventChip
              kind={k}
              time="07:30"
              title={t("ui.design.eventSample")}
              tags={k === "done" ? [t("ui.design.eventManual")] : []}
            />
          </span>
        ))}
      </div>
      <div className="ds-row">
        <span style={{ width: 160 }}>
          <EventChip
            kind="planned"
            time="09:00"
            title={t("ui.design.eventSample")}
            line
          />
        </span>
      </div>
      <RuleEditor
        value={rule}
        set={(p) => setRule((r) => ({ ...r, ...p }))}
        missed="once"
        setMissed={() => {}}
      />
      <h2>{t("ui.design.days")}</h2>
      <DayToggles
        label={t("ui.design.days")}
        value={days}
        options={wd.map((d) => ({ value: d, label: t(`schedule.wd.${d}`) }))}
        onChange={setDays}
      />
    </section>
  );
}
