import { Workflow } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { flowsApi } from "../../lib/api/flows";
import { DAYS, type MissedChoice, scheduleApi } from "../../lib/api/schedule";
import { Button } from "../../ui/Button";
import { DayToggles } from "../../ui/DayToggles";
import { Dialog } from "../../ui/Dialog";
import { Disclosure } from "../../ui/Disclosure";
import { FieldRow } from "../../ui/FieldRow";
import { Segmented } from "../../ui/Segmented";
import { Select } from "../../ui/Select";
import { TextArea } from "../../ui/TextArea";
import { TextField } from "../../ui/TextField";
import { reasonOf, saving } from "../../ui/toastStore";
import { clock, dayOf } from "./dates";
import {
  type Adv,
  type Basic,
  type Form,
  fieldsOf,
  graphOf,
  nameOf,
  ruleOf,
} from "./formRule";

/** How long typing settles before 「下次：…」 is asked for. */
const SETTLE_MS = 250;

/**
 * 「＋ 排程」 (wiki 17 FR-sch-18): who, when, what, and the next time shown
 * live under them; 「建立」 saves the two-card workflow.
 */
export function ScheduleForm({
  bots,
  start,
  onClose,
}: {
  bots: Bot[];
  start: Form;
  onClose: () => void;
}) {
  const t = useT();
  const [f, setF] = useState(start);
  const [next, setNext] = useState<number | null>(null);
  const [wrong, setWrong] = useState("");
  const [tried, setTried] = useState(false);
  const set = (p: Partial<Form>) => setF((old) => ({ ...old, ...p }));
  const rule = JSON.stringify(ruleOf(f));
  useEffect(() => {
    let live = true;
    const id = window.setTimeout(() => {
      const show = (ms: number | null, why: string) => {
        if (!live) return;
        setNext(ms);
        setWrong(why);
      };
      scheduleApi
        .next(JSON.parse(rule))
        .then((ms) => show(ms, ""))
        .catch((e) => show(null, reasonOf(e)));
    }, SETTLE_MS);
    return () => {
      live = false;
      window.clearTimeout(id);
    };
  }, [rule]);
  const needBot = f.bot === "" ? t("schedule.form.needBot") : "";
  const needTask = f.task.trim() === "" ? t("schedule.form.needTask") : "";
  const create = async () => {
    setTried(true);
    if (needBot || needTask || wrong) return;
    const made = await saving(() =>
      flowsApi.createFlow(nameOf(f.task), graphOf(f)),
    );
    if (made) onClose();
  };
  return (
    <Dialog
      title={t("schedule.form.title")}
      onClose={onClose}
      footer={
        <>
          <span className="sch-canvas-hint">
            <Workflow size={16} aria-hidden="true" />
            {t("schedule.form.canvas")}
          </span>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button variant="primary" onClick={() => void create()}>
            {t("schedule.form.create")}
          </Button>
        </>
      }
    >
      <FieldRow label={t("schedule.form.who")} stacked>
        <Select
          label={t("schedule.form.who")}
          value={f.bot}
          placeholder={
            bots.length ? t("schedule.form.pickBot") : t("schedule.form.noBots")
          }
          options={bots.map((b) => ({ value: String(b.id), label: b.name }))}
          onChange={(bot) => set({ bot })}
        />
        {tried && needBot ? (
          <span className="ui-field-error">{needBot}</span>
        ) : null}
      </FieldRow>
      <FieldRow label={t("schedule.form.when")} stacked>
        <div className="sch-when">
          <When f={f} set={set} />
          <Disclosure title={t("schedule.form.advanced")}>
            <Advanced f={f} set={set} />
          </Disclosure>
        </div>
      </FieldRow>
      <FieldRow label={t("schedule.form.what")} stacked>
        <TextArea
          aria-label={t("schedule.form.what")}
          placeholder={t("schedule.form.whatHint")}
          value={f.task}
          rows={3}
          error={tried ? needTask : ""}
          onChange={(e) => set({ task: e.target.value })}
        />
      </FieldRow>
      <p className={wrong ? "ui-field-error" : "sch-next"} aria-live="polite">
        {wrong ||
          (next === null
            ? ""
            : t("schedule.form.next", { when: nextWords(next, t) }))}
      </p>
    </Dialog>
  );
}

function nextWords(ms: number, t: ReturnType<typeof useT>): string {
  const d = new Date(ms);
  return t("schedule.form.nextDate", {
    m: d.getMonth() + 1,
    d: d.getDate(),
    w: t(`schedule.wd.${dayOf(ms)}`),
    time: clock(ms),
  });
}

function When({ f, set }: { f: Form; set: (p: Partial<Form>) => void }) {
  const t = useT();
  const show = fieldsOf(f);
  return (
    <div className="sch-when">
      <Segmented<Basic>
        label={t("schedule.form.freqLabel")}
        value={f.basic}
        onChange={(basic) => set({ basic, adv: "none" })}
        options={(["once", "days", "weeks", "months"] as const).map((v) => ({
          value: v,
          label: t(`schedule.form.freq.${v}`),
        }))}
      />
      <div className="sch-when-row">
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
      className="sch-num"
      aria-label={label}
      title={label}
      min={1}
      max={max}
      value={value}
      onChange={(e) => set(Number(e.target.value))}
    />
  );
}

function Advanced({ f, set }: { f: Form; set: (p: Partial<Form>) => void }) {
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
    <div className="sch-adv">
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
        value={f.missed}
        onChange={(missed) => set({ missed })}
        options={[
          { value: "once", label: t("schedule.form.missedOnce") },
          { value: "skip", label: t("schedule.form.missedSkip") },
        ]}
      />
    </div>
  );
}
