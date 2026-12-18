import { Workflow } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { type Flow, flowsApi } from "../../lib/api/flows";
import type { Schedule } from "../../lib/api/schedule";
import { nextText, ruleOf } from "../../lib/scheduleRule";
import { useNextTime } from "../../lib/useNextTime";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { FieldRow } from "../../ui/FieldRow";
import { RuleEditor } from "../../ui/RuleEditor";
import { Select } from "../../ui/Select";
import { TextArea } from "../../ui/TextArea";
import { saving } from "../../ui/toastStore";
import { applyFormToGraph, type Form, graphOf, nameOf } from "./formRule";

/**
 * 「＋ 排程」 / 「編輯排程」 (wiki 17 FR-sch-18): who, when, what, and the next
 * time shown live under them; creating saves a two-card workflow, editing
 * updates the schedule's trigger and first Bot card in place.
 */
export function ScheduleForm({
  bots,
  start,
  editing,
  onClose,
  onSaved,
}: {
  bots: Bot[];
  start: Form;
  editing?: Schedule;
  onClose: () => void;
  onSaved?: () => void;
}) {
  const t = useT();
  const [f, setF] = useState(start);
  const [tried, setTried] = useState(false);
  const [busy, setBusy] = useState(false);
  const [loaded, setLoaded] = useState<Flow | null>(null);
  const set = (p: Partial<Form>) => setF((old) => ({ ...old, ...p }));
  const { next, wrong } = useNextTime(useMemo(() => ruleOf(f), [f]));
  const needBot = f.bot === "" ? t("schedule.form.needBot") : "";
  const needTask = f.task.trim() === "" ? t("schedule.form.needTask") : "";

  useEffect(() => {
    if (!editing) {
      setLoaded(null);
      return;
    }
    let alive = true;
    flowsApi
      .flow(editing.id)
      .then((flow) => {
        if (alive) setLoaded(flow);
      })
      .catch(() => {
        if (alive) setLoaded(null);
      });
    return () => {
      alive = false;
    };
  }, [editing]);

  const submit = async () => {
    setTried(true);
    if (needBot || needTask || wrong || busy) return;
    setBusy(true);
    const saved = editing
      ? await saving(() => {
          const baseName = loaded?.name ?? editing.name;
          const keepCustomName = baseName && baseName !== nameOf(editing.task);
          const nextName = keepCustomName ? baseName : nameOf(f.task);
          const nextGraph = loaded
            ? applyFormToGraph(loaded.graph, f)
            : graphOf(f);
          return flowsApi.saveFlow(editing.id, nextName, nextGraph);
        })
      : await saving(() => flowsApi.createFlow(nameOf(f.task), graphOf(f)));
    setBusy(false);
    if (saved) {
      onSaved?.();
      onClose();
    }
  };

  return (
    <Dialog
      title={editing ? t("schedule.form.editTitle") : t("schedule.form.title")}
      onClose={onClose}
      footer={
        <>
          <span className="sch-canvas-hint">
            <Workflow size={16} aria-hidden="true" />
            {t("schedule.form.canvas")}
          </span>
          <Button onClick={onClose}>{t("common.cancel")}</Button>
          <Button
            variant="primary"
            disabled={busy}
            onClick={() => void submit()}
          >
            {editing ? t("schedule.form.save") : t("schedule.form.create")}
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
        <RuleEditor value={f} set={set} />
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
            : t("schedule.form.next", { when: nextText(next, t) }))}
      </p>
    </Dialog>
  );
}
