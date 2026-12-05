import { memo } from "react";
import { ChatFace } from "../../avatar/ChatFace";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import type { StepState } from "../../lib/api/flowRuns";
import type { FlowNode } from "../../lib/api/flows";
import type { Rule } from "../../lib/api/schedule";
import { whenText } from "../../lib/scheduleRule";
import { useNextTime } from "../../lib/useNextTime";
import { StatusPill } from "../../ui/StatusPill";
import { type CardText, iconOf, ruleOfNode } from "./cardText";
import { STEP_PILL as PILL } from "./runView";

/** The second line of a timed trigger: when it runs next (wiki 19 ui-v9-auto-flow); only such a card asks. */
function NextLine({ rule, sub }: { rule: Rule; sub: string }) {
  const t = useT();
  const { next } = useNextTime(rule);
  const line =
    next !== null
      ? t("flows.nextAt", { when: whenText(next, Date.now(), t) })
      : sub;
  return line ? <div className="fl-card-sub">{line}</div> : null;
}

/**
 * One card on the canvas: its kind, two lines, the state it has in the run
 * on screen, and the dots lines are dragged from (a condition has 是 and 否).
 * The board handles the pointer through the data attributes.
 */
export const FlowCard = memo(function FlowCard({
  node,
  text,
  bots,
  selected,
  faded,
  state,
  hit,
  lit,
  talk,
}: {
  node: FlowNode;
  text: CardText;
  bots: Bot[];
  selected: boolean;
  faded: boolean;
  state?: StepState;
  /** A search match. */
  hit?: boolean;
  /** A Bot just changed it (FR-wf-22). */
  lit?: boolean;
  /** Its conversation in the run can be opened beside the canvas (from the pill). */
  talk?: boolean;
}) {
  const t = useT();
  const Icon = iconOf(node);
  const rule = ruleOfNode(node);
  const face =
    text.bot === undefined ? undefined : bots.find((b) => b.id === text.bot);
  const cls = [
    "fl-card",
    selected ? "sel" : "",
    faded ? "faded" : "",
    state === "waiting" ? "waiting" : "",
    text.error ? "broken" : "",
    hit ? "hit" : "",
    lit ? "lit" : "",
  ]
    .filter(Boolean)
    .join(" ");
  const kind = t(`flows.kind.${node.type}`);
  return (
    <article
      className={cls}
      data-card={node.id}
      style={{ left: node.x, top: node.y }}
      title={faded ? t("flows.notReached") : undefined}
      aria-label={t("flows.card", { kind, title: text.title })}
    >
      <div className="fl-card-head">
        <Icon size={14} aria-hidden="true" />
        <span className="fl-card-kind">{kind}</span>
        {state ? (
          <span
            className={talk ? "fl-card-state talk" : "fl-card-state"}
            data-step={talk ? node.id : undefined}
            title={talk ? t("flows.openThread") : undefined}
          >
            <StatusPill status={PILL[state]}>
              {t(`flows.state.${state}`)}
            </StatusPill>
          </span>
        ) : null}
      </div>
      <div className="fl-card-body">
        {face ? (
          <span className="fl-card-face">
            <ChatFace bot={face} bots={bots} scale={1} />
          </span>
        ) : null}
        <div className="fl-card-lines">
          <div className="fl-card-title">{text.title}</div>
          {text.error ? (
            <div className="fl-card-error">{text.error}</div>
          ) : rule ? (
            <NextLine rule={rule} sub={text.sub} />
          ) : text.sub ? (
            <div className="fl-card-sub">{text.sub}</div>
          ) : null}
        </div>
      </div>
      <span className="fl-in" aria-hidden="true" />
      {node.type === "check" ? (
        <>
          <span
            className="fl-port yes"
            data-port="yes"
            title={t("flows.portYes")}
          >
            <span className="fl-port-label">{t("flows.yes")}</span>
          </span>
          <span className="fl-port no" data-port="no" title={t("flows.portNo")}>
            <span className="fl-port-label">{t("flows.no")}</span>
          </span>
        </>
      ) : (
        <span className="fl-port" data-port="out" title={t("flows.port")} />
      )}
    </article>
  );
});
