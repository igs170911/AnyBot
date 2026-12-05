import { useT } from "../i18n";
import { DAYS, type MissedChoice } from "../lib/api/schedule";
import {
  type Adv,
  type Basic,
  fieldsOf,
  type RuleForm,
} from "../lib/scheduleRule";
import { DayToggles } from "./DayToggles";
import { Disclosure } from "./Disclosure";
import { Segmented } from "./Segmented";
import { Select } from "./Select";
import { TextField } from "./TextField";
import "./ruleEditor.css";

/**
 * 「什麼時候」 of a schedule (wiki 17 FR-sch-2, 8): 一次／每天／每週／每月 with
 * the date, weekdays or day and the time; the other frequencies and what to do
 * with missed times under 「進階」. The 「＋ 排程」 form and the canvas's 定時
 * trigger both edit a rule with this.
 */
export function RuleEditor({
  value,
  set,
  missed,
  setMissed,
}: {
  value: RuleForm;
  set: (p: Partial<RuleForm>) => void;
  missed: MissedChoice;
  setMissed: (m: MissedChoice) => void;
}) {
  const t = useT();
  return (
    <div className="rule-when">
      <When f={value} set={set} />
      <Disclosure title={t("schedule.form.advanced")}>
        <Advanced f={value} set={set} missed={missed} setMissed={setMissed} />
      </Disclosure>
    </div>
  );
}

function When({
  f,
  set,
}: {
  f: RuleForm;
  set: (p: Partial<RuleForm>) => void;
}) {
  const t = useT();
  const show = fieldsOf(f);
  return (
    <div className="rule-when">
      <Segmented<Basic>
        label={t("schedule.form.freqLabel")}
        value={f.basic}
        onChange={(basic) => set({ basic, adv: "none" })}
        options={(["once", "days", "weeks", "months"] as const).map((v) => ({
          value: v,
          label: t(`schedule.form.freq.${v}`),
        }))}
      />
      <div className="rule-when-row">
        {show.days ? (
          <DayToggles
            label={t("schedule.form.days")}
            value={f.days}
            options={DAYS.map((d) => ({
              value: d,
              label: t(`schedule.wd.${d}`),
            }))}
            onChange={(days) => set({ days })}
          />
        ) : null}
        {show.date ? (
          <TextField
            type="date"
            aria-label={t("schedule.form.date")}
            value={f.date}
            onChange={(e) => set({ date: e.target.value })}
          />
        ) : null}
        {show.month ? (
          <Num
            label={t("schedule.form.month")}
            value={f.month}
            max={12}
            set={(month) => set({ month })}
          />
        ) : null}
        {show.monthDay ? (
          <Num
            label={t("schedule.form.monthDay")}
            value={f.monthDay}
            max={31}
            set={(monthDay) => set({ monthDay })}
          />
        ) : null}
        {show.every ? (
          <Num
            label={t("schedule.form.every")}
            value={f.every}
            max={999}
            set={(every) => set({ every })}
          />
        ) : null}
        {show.time ? (
          <TextField
            type="time"
            aria-label={t("schedule.form.time")}
            value={f.time}
            onChange={(e) => set({ time: e.target.value })}
          />
        ) : null}
      </div>
    </div>
  );
}

function Num({
  label,
  value,
  max,
  set,
}: {
  label: string;
  value: number;
  max: number;
  set: (n: number) => void;
}) {
  return (
    <TextField
      type="number"
      className="rule-num"
      aria-label={label}
      title={label}
      min={1}
      max={max}
      value={value}
      onChange={(e) => set(Number(e.target.value))}
    />
  );
}

function Advanced({
  f,
  set,
  missed,
  setMissed,
}: {
  f: RuleForm;
  set: (p: Partial<RuleForm>) => void;
  missed: MissedChoice;
  setMissed: (m: MissedChoice) => void;
}) {
  const t = useT();
  const advs: Adv[] = [
    "none",
    "minutes",
    "hours",
    "days",
    "workdays",
    "weeks",
    "years",
  ];
  return (
    <div className="rule-adv">
      <Select<Adv>
        label={t("schedule.form.advFreqLabel")}
        value={f.adv}
        options={advs.map((v) => ({
          value: v,
          label: t(`schedule.form.advFreq.${v}`),
        }))}
        onChange={(adv) =>
          set({ adv, every: adv === "minutes" ? 30 : f.every })
        }
      />
      <Segmented<MissedChoice>
        label={t("schedule.form.missed")}
        value={missed}
        onChange={setMissed}
        options={[
          { value: "once", label: t("schedule.form.missedOnce") },
          { value: "skip", label: t("schedule.form.missedSkip") },
        ]}
      />
    </div>
  );
}
