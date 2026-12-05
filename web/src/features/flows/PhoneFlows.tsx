import { Play, Square, Workflow } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { whenText } from "../../lib/activityState";
import type { Bot } from "../../lib/api";
import { type Flow, flowsApi, type Graph } from "../../lib/api/flows";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { Page } from "../../ui/Page";
import { Section } from "../../ui/Section";
import { StatusPill } from "../../ui/StatusPill";
import { cardText } from "./cardText";
import { STEP_PILL } from "./runView";
import { triggerName } from "./triggers";
import { useRunning } from "./useRunning";

/** The cards a run goes through, nearest the trigger first (no trigger, no unlinked ones). */
export function stepsInOrder(g: Graph) {
  const start = g.nodes.find((n) => n.type === "trigger");
  const order: number[] = [];
  const todo = start ? [start.id] : [];
  const seen = new Set(todo);
  while (todo.length > 0) {
    const at = todo.shift() as number;
    if (at !== start?.id) order.push(at);
    for (const e of g.edges)
      if (e.from === at && !seen.has(e.to)) {
        seen.add(e.to);
        todo.push(e.to);
      }
  }
  return order.flatMap((id) => g.nodes.filter((n) => n.id === id));
}

/** When a scheduled workflow runs next (from its timer). */
function useNext(flow: Flow): number | null {
  const scheduled = flow.graph.nodes.some(
    (n) => n.type === "trigger" && n.on === "schedule",
  );
  const [next, setNext] = useState<number | null>(null);
  useEffect(() => {
    if (!scheduled) return;
    flowsApi
      .flow(flow.id)
      .then((f) => setNext(f.schedule?.next_ms ?? null))
      .catch(() => setNext(null));
  }, [flow.id, scheduled]);
  return scheduled ? next : null;
}

/**
 * One workflow on a phone (FR-wf-20): its trigger, when it runs next, each
 * card's state in the latest run, and 執行／停止／繼續／接著跑. Editing is on
 * a computer or by asking a Bot.
 */
function PhoneFlowCard({ flow, bots }: { flow: Flow; bots: Bot[] }) {
  const t = useT();
  const r = useRunning(flow.id, flow.graph, bots, async () => {});
  const next = useNext(flow);
  const trigger = flow.graph.nodes.find((n) => n.type === "trigger");
  const on = trigger?.type === "trigger" ? trigger.on : undefined;
  const hint = [
    triggerName(on),
    next ? t("flows.next", { when: whenText(next, Date.now()) }) : null,
  ]
    .filter(Boolean)
    .join(" · ");
  const v = r.view;
  return (
    <Section title={flow.name} hint={hint}>
      <ol className="fl-phone-steps">
        {stepsInOrder(flow.graph).map((n, i) => {
          const state = v.states.get(n.id);
          return (
            <li key={n.id}>
              <span className="sub">{t("flows.stepK", { k: i + 1 })}</span>
              <span className="fl-phone-step-title">
                {cardText(n, bots).title}
              </span>
              {state ? (
                <StatusPill status={STEP_PILL[state]}>
                  {t(`flows.state.${state}`)}
                </StatusPill>
              ) : null}
            </li>
          );
        })}
      </ol>
      {v.waiting !== null ? (
        <p>{t("flows.wait", { prompt: v.waiting })}</p>
      ) : null}
      <div className="fl-phone-actions">
        {v.waiting !== null ? (
          <Button variant="primary" onClick={r.goOn}>
            {t("flows.go")}
          </Button>
        ) : null}
        {v.stoppedAt !== null ? (
          <Button variant="primary" onClick={r.resume}>
            {t("flows.resume")}
          </Button>
        ) : null}
        {v.going || v.stoppedAt !== null ? (
          <Button onClick={r.stop}>
            <Square size={16} aria-hidden="true" />
            {t("flows.stop")}
          </Button>
        ) : (
          <Button onClick={r.run}>
            <Play size={16} aria-hidden="true" />
            {t("flows.run")}
          </Button>
        )}
      </div>
    </Section>
  );
}

/** Phones get no canvas (FR-wf-2): a card per workflow (FR-wf-20). */
export function PhoneFlows({ flows, bots }: { flows: Flow[]; bots: Bot[] }) {
  const t = useT();
  return (
    <Page title={t("flows.title")}>
      <p className="sub">{t("flows.phoneNote")}</p>
      {flows.length === 0 ? (
        <EmptyState icon={Workflow} text={t("flows.empty")} />
      ) : (
        <div className="fl-phone-list">
          {flows.map((f) => (
            <PhoneFlowCard key={f.id} flow={f} bots={bots} />
          ))}
        </div>
      )}
    </Page>
  );
}
