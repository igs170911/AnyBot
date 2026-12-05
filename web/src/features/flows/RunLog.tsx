import { ExternalLink } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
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
import { Button } from "../../ui/Button";
import { Drawer } from "../../ui/Drawer";
import { EmptyState } from "../../ui/EmptyState";
import { type Status, StatusPill } from "../../ui/StatusPill";
import { cardText, KIND_ICON } from "./cardText";
import { byText, tookText } from "./runView";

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

/** Where a card's conversation is, when it had one. */
export function stepHref(s: FlowStep, g: Graph): string | null {
  const n = g.nodes.find((x) => x.id === s.node);
  if (!s.thread_id || !n) return null;
  const bot =
    n.type === "bot"
      ? n.bot
      : n.type === "check" && n.judge.by === "bot"
        ? n.judge.bot
        : null;
  return bot ? `#/chat/${bot}/${s.thread_id}` : null;
}

function Step({ s, graph, bots }: { s: FlowStep; graph: Graph; bots: Bot[] }) {
  const t = useT();
  const n = graph.nodes.find((x) => x.id === s.node);
  const Icon = n ? KIND_ICON[n.type] : KIND_ICON.prompt;
  const href = stepHref(s, graph);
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
  const [runs, setRuns] = useState<FlowRun[] | null>(null);
  const [more, setMore] = useState(false);
  const load = useCallback(() => {
    flowRunsApi
      .flowRuns(flowId, undefined, PAGE)
      .then((rs) => {
        setRuns(rs);
        setMore(rs.length === PAGE);
      })
      .catch(() => setRuns([]));
  }, [flowId]);
  useEffect(() => {
    load();
    return onServerEvent((ev) => {
      if (ev.kind === "flow.run" || ev.kind === "flow.step") load();
    });
  }, [load]);
  const next = () => {
    const last = runs?.at(-1);
    if (!last) return;
    flowRunsApi.flowRuns(flowId, last.id, PAGE).then((rs) => {
      setRuns((old) => [...(old ?? []), ...rs]);
      setMore(rs.length === PAGE);
    });
  };
  const now = Date.now();
  return (
    <Drawer title={t("flows.runs")} onClose={close}>
      {runs?.length === 0 ? (
        <EmptyState icon={KIND_ICON.trigger} text={t("flows.noRuns")} />
      ) : null}
      <ol className="fl-runs">
        {(runs ?? []).map((r) => (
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
                <Step key={s.node} s={s} graph={graph} bots={bots} />
              ))}
            </ol>
          </li>
        ))}
      </ol>
      {more ? <Button onClick={next}>{t("flows.more")}</Button> : null}
    </Drawer>
  );
}
