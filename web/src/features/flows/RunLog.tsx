import { ExternalLink } from "lucide-react";
import { useEffect } from "react";
import { useT } from "../../i18n";
import { whenText } from "../../lib/activityState";
import type { Bot } from "../../lib/api";
import {
  type FlowRun,
  type FlowStep,
  flowRunsApi,
} from "../../lib/api/flowRuns";
import type { Graph } from "../../lib/api/flows";
import { codedText } from "../../lib/codedText";
import { onServerEvent } from "../../lib/eventStream";
import { flowChatHref } from "../../lib/flowBeside";
import { useInfinite } from "../../lib/useInfinite";
import { Button } from "../../ui/Button";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { Skeleton } from "../../ui/Skeleton";
import { type Status, StatusPill } from "../../ui/StatusPill";
import { cardText, KIND_ICON } from "./cardText";
import { byText, stepChat, tookText } from "./runView";

const PAGE = 20;

const RUN_PILL: Record<string, Status> = {
  done: "ok",
  running: "running",
  queued: "untested",
  waiting: "wait",
  failed: "error",
  stopped: "untested",
  interrupted: "error",
  refused: "error",
};

/** Where a card's conversation is, beside the canvas, once it has one. */
export function stepHref(s: FlowStep, g: Graph, flow: number): string | null {
  const c = stepChat(s, g);
  return c ? flowChatHref(flow, c.bot, c.thread) : null;
}

function Step({
  s,
  graph,
  bots,
  flow,
  opened,
}: {
  s: FlowStep;
  graph: Graph;
  bots: Bot[];
  flow: number;
  /** The conversation opens beside the canvas: the log makes room. */
  opened: () => void;
}) {
  const t = useT();
  const n = graph.nodes.find((x) => x.id === s.node);
  const Icon = n ? KIND_ICON[n.type] : KIND_ICON.prompt;
  const href = stepHref(s, graph, flow);
  const line =
    codedText(s.why) || s.output.split("\n").find((l) => l.trim()) || "";
  return (
    <li className="fl-step">
      <Icon size={16} aria-hidden="true" />
      <div className="fl-step-lines">
        <span className="fl-step-title">
          {n ? cardText(n, bots).title : `#${s.node}`}
          <span className="sub">
            {t(`flows.state.${s.state}`)}
            {s.ms !== null ? ` · ${tookText(s.ms)}` : ""}
          </span>
        </span>
        {line ? <span className="sub fl-step-out">{line}</span> : null}
      </div>
      {href ? (
        <a
          href={href}
          onClick={opened}
          aria-label={t("flows.openThread")}
          title={t("flows.openThread")}
        >
          <ExternalLink size={16} aria-hidden="true" />
        </a>
      ) : null}
    </li>
  );
}

/** 「執行紀錄」: every run, newest first, a page at a time (FR-wf-19). */
export function RunLog({
  flowId,
  graph,
  bots,
  close,
}: {
  flowId: number;
  graph: Graph;
  bots: Bot[];
  close: () => void;
}) {
  const t = useT();
  const log = useInfinite<FlowRun, number>(String(flowId), async (before) => {
    const items = await flowRunsApi.flowRuns(flowId, before ?? undefined, PAGE);
    const last = items.at(-1);
    return { items, next: last && items.length === PAGE ? last.id : null };
  });
  const { reload } = log;
  useEffect(
    () =>
      onServerEvent((ev) => {
        if (ev.kind === "flow.run" || ev.kind === "flow.step") reload();
      }),
    [reload],
  );
  const now = Date.now();
  return (
    <Drawer title={t("flows.runs")} onClose={close}>
      {log.items.length === 0 && log.done ? (
        <EmptyState icon={KIND_ICON.trigger} text={t("flows.noRuns")} />
      ) : null}
      <ol className="fl-runs">
        {log.items.map((r) => (
          <li key={r.id} className="fl-run">
            <div className="fl-run-head">
              <b>{whenText(r.started_ms ?? r.created_ms, now)}</b>
              <span className="sub">{byText(r.by, bots)}</span>
              <StatusPill status={RUN_PILL[r.state] ?? "untested"}>
                {t(`flows.state.${r.state}`)}
              </StatusPill>
            </div>
            {r.why ? <p className="sub">{codedText(r.why)}</p> : null}
            <ol className="fl-steps">
              {r.steps.map((s) => (
                <Step
                  key={s.node}
                  s={s}
                  graph={graph}
                  bots={bots}
                  flow={flowId}
                  opened={close}
                />
              ))}
            </ol>
          </li>
        ))}
      </ol>
      {log.failed ? (
        <ErrorNote text={t("flows.runsFailed")} retry={reload} />
      ) : null}
      {log.loading ? <Skeleton rows={2} /> : null}
      {log.items.length > 0 && !log.done && !log.failed && !log.loading ? (
        <Button onClick={log.more}>{t("flows.more")}</Button>
      ) : null}
    </Drawer>
  );
}
