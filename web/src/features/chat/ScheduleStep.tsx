import { CalendarClock } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import { type Flow, flowsApi } from "../../lib/api/flows";
import type { StepLine } from "../../lib/chatTypes";
import { onServerEvent } from "../../lib/eventStream";
import { flowChatHref } from "../../lib/flowBeside";
import { go, useRoute } from "../../lib/router";
import { repeatText, whenText } from "../../lib/scheduleRule";
import { Button } from "../../ui/Button";
import { ListRow } from "../../ui/ListRow";
import { deleteFlow } from "../../ui/undoDelete";

/** The time rule of a workflow's trigger, when it runs on a schedule. */
function ruleOf(f: Flow) {
  const tr = f.graph.nodes.find((n) => n.type === "trigger");
  return tr?.type === "trigger" && tr.on === "schedule" ? tr.rule : undefined;
}

/**
 * A schedule a Bot made with the workflow tool, as a card in its answer (wiki 17 FR-sch-19): the
 * name, how it repeats and when it runs next; 改 opens the canvas with this chat beside it, 刪除
 * can be undone. It follows the workflow as it changes.
 */
export function ScheduleStep({
  flowId,
  threadId,
}: {
  flowId: number;
  threadId?: number | null;
}) {
  const t = useT();
  const route = useRoute();
  const [flow, setFlow] = useState<Flow | null | undefined>(undefined);
  const load = useCallback(() => {
    flowsApi
      .flow(flowId)
      .then(setFlow)
      .catch(() => setFlow(null));
  }, [flowId]);
  useEffect(() => {
    load();
    return onServerEvent((ev) => {
      if (ev.kind !== "flow.changed") return;
      if ((ev.body as { flow_id?: number }).flow_id === flowId) load();
    });
  }, [flowId, load]);
  if (flow === undefined) return null;
  if (flow === null)
    return <p className="sched-gone sub">{t("chat.sched.gone")}</p>;
  // made manual again later: no schedule to show
  const rule = ruleOf(flow);
  if (!rule) return null;
  const bot =
    route.page === "chat" ? (route.bot ?? route.beside?.bot) : undefined;
  const edit = () =>
    go(
      bot && threadId
        ? flowChatHref(flow.id, bot, threadId)
        : `#/automation/${flow.id}`,
    );
  const next = flow.schedule?.next_ms;
  return (
    <section
      className="sched-card"
      aria-label={t("chat.sched.label", { name: flow.name })}
    >
      <ListRow
        icon={CalendarClock}
        title={flow.name}
        meta={[
          `${repeatText(rule, t)} ${rule.time ?? ""}`.trim(),
          flow.schedule?.paused
            ? t("chat.sched.paused")
            : typeof next === "number" &&
              t("chat.sched.next", { when: whenText(next, Date.now(), t) }),
        ]}
        actions={
          <>
            <Button size="sm" onClick={edit}>
              {t("chat.sched.edit")}
            </Button>
            <Button
              size="sm"
              variant="ghost"
              onClick={() => void deleteFlow(flow, { back: load })}
            >
              {t("chat.sched.remove")}
            </Button>
          </>
        }
      />
    </section>
  );
}

/** The schedule cards of an answer's workflow calls, one per workflow (the last call wins). */
export function ScheduleSteps({
  steps,
  threadId,
}: {
  steps?: StepLine[];
  threadId?: number | null;
}) {
  const ids = new Set<number>();
  for (const s of steps ?? [])
    if (s.detail?.kind === "flow" && s.detail.scheduled)
      ids.add(s.detail.flow_id);
  return (
    <>
      {[...ids].map((id) => (
        <ScheduleStep key={id} flowId={id} threadId={threadId} />
      ))}
    </>
  );
}
