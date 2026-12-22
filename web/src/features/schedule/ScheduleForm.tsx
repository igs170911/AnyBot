import { Workflow } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { type Flow, flowsApi } from "../../lib/api/flows";
import type { Schedule } from "../../lib/api/schedule";
import { nextText, ruleOf } from "../../lib/scheduleRule";
import { useNextTime } from "../../lib/useNextTime";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { ErrorNote } from "../../ui/ErrorNote";
import { FieldRow } from "../../ui/FieldRow";
import { RuleEditor } from "../../ui/RuleEditor";
import { Select } from "../../ui/Select";
import { TextArea } from "../../ui/TextArea";
import { saving } from "../../ui/toastStore";
import {
  applyFormToGraph,
  type Form,
  graphOf,
  hasBotCard,
  nameOf,
} from "./formRule";

/**
 * 「＋ 排程」 / 「編輯排程」 (wiki 17 FR-sch-18): who, when, what, and the next
 * time shown live under them; creating saves a two-card workflow, editing
 * updates the schedule's trigger and first Bot card in place. An edit can only
 * be saved once the workflow is read: anything else would replace its cards.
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
  const [failed, setFailed] = useState(false);
  const set = (p: Partial<Form>) => setF((old) => ({ ...old, ...p }));
  const { next, wrong } = useNextTime(useMemo(() => ruleOf(f), [f]));
  const noBotCard =
    editing !== undefined &&
    (loaded ? !hasBotCard(loaded.graph) : editing.bot === null);
  const needBot = !noBotCard && f.bot === "" ? t("schedule.form.needBot") : "";
  const needTask =
    !noBotCard && f.task.trim() === "" ? t("schedule.form.needTask") : "";

  const load = useCallback(() => {
    if (!editing) return;
    let alive = true;
    setFailed(false);
    flowsApi
      .flow(editing.id)
      .then((flow) => alive && setLoaded(flow))
      .catch(() => alive && setFailed(true));
    return () => {
      alive = false;
    };
  }, [editing]);
  useEffect(load, [load]);
  const waiting = editing !== undefined && loaded === null;

  const store = (): Promise<Flow> => {
    if (!editing || !loaded)
      return flowsApi.createFlow(nameOf(f.task), graphOf(f));
    const keepName = loaded.name !== "" && loaded.name !== nameOf(editing.task);
    return flowsApi.saveFlow(
      editing.id,
      keepName ? loaded.name : nameOf(f.task),
      applyFormToGraph(loaded.graph, f),
    );
  };

  const submit = async () => {
    setTried(true);
    if (needBot || needTask || wrong || busy || waiting) return;
    setBusy(true);
    const saved = await saving(store);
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
            disabled={busy || waiting}
            onClick={() => void submit()}
          >
            {editing ? t("schedule.form.save") : t("schedule.form.create")}
          </Button>
        </>
      }
    >
      {failed ? (
        <ErrorNote text={t("schedule.form.loadFailed")} retry={load} />
      ) : null}
      {noBotCard ? (
        <p className="sch-next">{t("schedule.form.noBotCard")}</p>
      ) : (
        <FieldRow label={t("schedule.form.who")} stacked>
          <Select
            label={t("schedule.form.who")}
            value={f.bot}
            placeholder={
              bots.length
                ? t("schedule.form.pickBot")
                : t("schedule.form.noBots")
            }
            options={bots.map((b) => ({ value: String(b.id), label: b.name }))}
            onChange={(bot) => set({ bot })}
          />
          {tried && needBot ? (
            <span className="ui-field-error">{needBot}</span>
          ) : null}
        </FieldRow>
      )}
      <FieldRow label={t("schedule.form.when")} stacked>
        <RuleEditor value={f} set={set} />
      </FieldRow>
      {noBotCard ? null : (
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
      )}
      <p className={wrong ? "ui-field-error" : "sch-next"} aria-live="polite">
        {wrong ||
          (next === null
            ? ""
            : t("schedule.form.next", { when: nextText(next, t) }))}
      </p>
    </Dialog>
  );
}
