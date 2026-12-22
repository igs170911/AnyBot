import { Play, Square, Workflow } from "lucide-react";
import { useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import type { Flow, Graph } from "../../lib/api/flows";
import { whenText } from "../../lib/scheduleRule";
import { useNextTime } from "../../lib/useNextTime";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { RowButton } from "../../ui/RowButton";
import { SearchField } from "../../ui/SearchField";
import { Section } from "../../ui/Section";
import { StatusPill } from "../../ui/StatusPill";
import { cardText, ruleOfNode } from "./cardText";
import { FlowPager } from "./FlowPager";
import { FlowsFrame } from "./FlowsFrame";
import { applyClientFilter } from "./flowSummary";
import { STEP_PILL } from "./runView";
import { triggerName } from "./triggers";
import { useRunning } from "./useRunning";

const PHONE_PAGE_SIZE = 10;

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

/**
 * One workflow on a phone (FR-wf-20): its trigger, when it runs next, each
 * card's state in the latest run (a step with a conversation links to it),
 * and 執行／停止／繼續／接著跑. Editing is on
 * a computer or by asking a Bot.
 */
function PhoneFlowCard({ flow, bots }: { flow: Flow; bots: Bot[] }) {
  const t = useT();
  const r = useRunning(flow.id, flow.graph, bots, async () => {});
  const trigger = flow.graph.nodes.find((n) => n.type === "trigger");
  const on = trigger?.type === "trigger" ? trigger.on : undefined;
  const rule = trigger ? ruleOfNode(trigger) : null;
  const { next } = useNextTime(rule);
  const hint = [
    triggerName(on),
    next !== null && rule
      ? t("flows.nextAt", { when: whenText(next, Date.now(), t) })
      : null,
  ]
    .filter(Boolean)
    .join(" · ");
  const v = r.view;
  return (
    <Section title={flow.name} hint={hint}>
      <ol className="fl-phone-steps">
        {stepsInOrder(flow.graph).map((n, i) => {
          const state = v.states.get(n.id);
          const talk = v.chats.get(n.id);
          const title = cardText(n, bots).title;
          return (
            <li key={n.id}>
              <span className="sub">{t("flows.stepK", { k: i + 1 })}</span>
              {/* its conversation in the run, watched live while the Bot works */}
              {talk ? (
                <a
                  className="fl-phone-step-title"
                  href={`#/chat/${talk.bot}/${talk.thread}`}
                >
                  {title}
                </a>
              ) : (
                <span className="fl-phone-step-title">{title}</span>
              )}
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

/** Phones get no canvas (FR-wf-2): a filterable, paginated list of cards (FR-wf-20). */
export function PhoneFlows({ flows, bots }: { flows: Flow[]; bots: Bot[] }) {
  const t = useT();
  const [botFilter, setBotFilter] = useState("all");
  const [q, setQ] = useState("");
  const [page, setPage] = useState(1);

  const paged = applyClientFilter(flows, {
    bot_id: botFilter,
    q,
    page,
    page_size: PHONE_PAGE_SIZE,
  });
  const botChips = bots.filter(
    (b) =>
      (paged.bot_counts[String(b.id)] ?? 0) > 0 || botFilter === String(b.id),
  );
  // by what there is, not by what is left: a search must not take its own field away
  const all = applyClientFilter(flows, {});
  const groups =
    bots.filter((b) => (all.bot_counts[String(b.id)] ?? 0) > 0).length +
    (all.unassigned_count > 0 ? 1 : 0);
  const showControls = flows.length > PHONE_PAGE_SIZE || groups > 1;

  return (
    <FlowsFrame>
      <p className="sub">{t("flows.phoneNote")}</p>
      {flows.length === 0 ? (
        <EmptyState icon={Workflow} text={t("flows.empty")} />
      ) : (
        <>
          {showControls ? (
            <div className="fl-phone-controls">
              <SearchField
                label={t("flows.overview.searchLabel")}
                placeholder={t("flows.overview.searchPlaceholder")}
                value={q}
                onChange={(v) => {
                  setQ(v);
                  setPage(1);
                }}
              />
              <nav
                className="fl-bot-tabs"
                aria-label={t("flows.overview.botFilterLabel")}
              >
                <RowButton
                  className={`fl-bot-chip${botFilter === "all" ? " active" : ""}`}
                  aria-pressed={botFilter === "all"}
                  onClick={() => {
                    setBotFilter("all");
                    setPage(1);
                  }}
                >
                  <span>{t("flows.overview.allBots")}</span>
                  <span className="fl-chip-count">{flows.length}</span>
                </RowButton>
                {botChips.map((b) => (
                  <RowButton
                    key={b.id}
                    className={`fl-bot-chip${botFilter === String(b.id) ? " active" : ""}`}
                    aria-pressed={botFilter === String(b.id)}
                    onClick={() => {
                      setBotFilter(String(b.id));
                      setPage(1);
                    }}
                  >
                    {b.face ? (
                      <BotFace face={b.face} scale={1} title={b.name} />
                    ) : null}
                    <span>{b.name}</span>
                    <span className="fl-chip-count">
                      {paged.bot_counts[String(b.id)] ?? 0}
                    </span>
                  </RowButton>
                ))}
                {paged.unassigned_count > 0 || botFilter === "none" ? (
                  <RowButton
                    className={`fl-bot-chip${botFilter === "none" ? " active" : ""}`}
                    aria-pressed={botFilter === "none"}
                    onClick={() => {
                      setBotFilter("none");
                      setPage(1);
                    }}
                  >
                    <span>{t("flows.overview.unassigned")}</span>
                    <span className="fl-chip-count">
                      {paged.unassigned_count}
                    </span>
                  </RowButton>
                ) : null}
              </nav>
            </div>
          ) : null}
          {paged.flows.length === 0 ? (
            <EmptyState
              icon={Workflow}
              text={t("flows.overview.noMatch")}
              action={
                <Button
                  onClick={() => {
                    setBotFilter("all");
                    setQ("");
                    setPage(1);
                  }}
                >
                  {t("flows.overview.clearFilters")}
                </Button>
              }
            />
          ) : (
            <div className="fl-phone-list">
              {paged.flows.map((f) => (
                <PhoneFlowCard key={f.id} flow={f} bots={bots} />
              ))}
            </div>
          )}
          <FlowPager
            page={paged.page}
            pageSize={paged.page_size}
            total={paged.total}
            onChange={setPage}
          />
        </>
      )}
    </FlowsFrame>
  );
}
