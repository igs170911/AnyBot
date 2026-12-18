import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { type FlowRun, flowRunsApi } from "../../lib/api/flowRuns";
import { type Schedule, scheduleApi } from "../../lib/api/schedule";
import { codedText } from "../../lib/codedText";
import { go } from "../../lib/router";
import { repeatText, whenText } from "../../lib/scheduleRule";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { FieldRow } from "../../ui/FieldRow";
import { reasonOf, saving, toast } from "../../ui/toastStore";
import { Avatar } from "./Avatar";
import type { Entry } from "./model";

/**
 * A schedule's card (wiki 17 FR-sch-17): its Bot, this time and how it went,
 * how it repeats, how the last run went and what it does; 刪除、編輯、打開對話、
 * 現在跑一次、暫停／繼續 and 打開畫布.
 */
export function ScheduleCard({
  schedule: s,
  entry,
  bots,
  now,
  onClose,
  onEdit,
  onDelete,
}: {
  schedule: Schedule;
  entry?: Entry;
  bots: Bot[];
  now: number;
  onClose: () => void;
  onEdit?: (s: Schedule) => void;
  onDelete?: (s: Schedule) => void;
}) {
  const t = useT();
  const [last, setLast] = useState<FlowRun | null | undefined>(undefined);
  useEffect(() => {
    flowRunsApi
      .flowRuns(s.id, undefined, 1)
      .then((r) => setLast(r[0] ?? null))
      .catch(() => setLast(null));
  }, [s.id]);
  const bot = bots.find((b) => b.id === s.bot);
  const thread =
    last?.steps.find((x) => x.thread_id !== null)?.thread_id ?? null;
  const at = entry?.at ?? s.next_ms;
  const runNow = async () => {
    try {
      await flowRunsApi.runFlow(s.id);
      onClose();
    } catch (e) {
      toast.failed(reasonOf(e));
    }
  };
  const flip = async () => {
    const done = await saving(() =>
      s.paused ? scheduleApi.resume(s.id) : scheduleApi.pause(s.id),
    );
    if (done) onClose();
  };
  return (
    <Dialog
      title={s.name}
      onClose={onClose}
      footer={
        <>
          {onDelete ? (
            <Button
              variant="danger"
              onClick={() => {
                onClose();
                onDelete(s);
              }}
            >
              {t("schedule.card.delete")}
            </Button>
          ) : null}
          {onEdit ? (
            <Button
              onClick={() => {
                onClose();
                onEdit(s);
              }}
            >
              {t("schedule.card.edit")}
            </Button>
          ) : null}
          <Button onClick={() => go(`#/automation/${s.id}`)}>
            {t("schedule.card.openCanvas")}
          </Button>
          <Button onClick={() => void flip()}>
            {s.paused ? t("schedule.card.resume") : t("schedule.card.pause")}
          </Button>
          <Button
            disabled={thread === null || s.bot === null}
            onClick={() => go(`#/chat/${s.bot}/${thread}`)}
          >
            {t("schedule.card.openChat")}
          </Button>
          <Button variant="primary" onClick={() => void runNow()}>
            {t("schedule.card.runNow")}
          </Button>
        </>
      }
    >
      <FieldRow label={t("schedule.card.bot")} stacked>
        <span className="sch-card-bot">
          <Avatar bots={bots} bot={s.bot} scale={2} />
          {bot?.name ?? t("schedule.card.noBot")}
        </span>
      </FieldRow>
      {at !== null ? (
        <FieldRow label={t("schedule.card.when")} stacked>
          {[
            whenText(at, now, t),
            entry ? t(`ui.event.${entry.kind}`) : "",
            ...(entry?.tags ?? []),
          ]
            .filter(Boolean)
            .join(" · ")}
        </FieldRow>
      ) : null}
      <FieldRow label={t("schedule.card.repeat")} stacked>
        {[
          repeatText(s.rule, t),
          s.paused ? t("schedule.card.paused") : "",
          codedText(s.paused_why),
        ]
          .filter(Boolean)
          .join(" · ")}
      </FieldRow>
      <FieldRow label={t("schedule.card.last")} stacked>
        {last
          ? [
              t(
                `ui.event.${last.state === "waiting" ? "running" : last.state}`,
              ),
              whenText(last.started_ms ?? last.created_ms, now, t),
              codedText(last.why),
            ]
              .filter(Boolean)
              .join(" · ")
          : last === null
            ? t("schedule.card.lastNone")
            : ""}
      </FieldRow>
      <FieldRow label={t("schedule.card.task")} stacked>
        <p className="sch-task">{s.task}</p>
      </FieldRow>
    </Dialog>
  );
}
