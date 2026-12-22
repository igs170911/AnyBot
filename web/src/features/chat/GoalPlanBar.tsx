import {
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Circle,
  ClipboardList,
  Target,
} from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import { RowButton } from "../../ui/RowButton";
import {
  GOAL_ABANDON,
  goalAgain,
  PLAN_ABANDON,
  PLAN_APPROVE,
  PLAN_CHANGE_PREFIX,
  parseGoalPlan,
} from "./goalPlan";

/**
 * Interactive bar above the chat composer for `/plan` approval and `/goal` progress,
 * modelled on grok-build's plan approval view and active goal tracker.
 */
export function GoalPlanBar({
  workNotes,
  running,
  onSend,
  onRevise,
}: {
  workNotes: string;
  running: boolean;
  onSend: (text: string) => void;
  onRevise: (prefix: string) => void;
}) {
  const t = useT();
  const [expanded, setExpanded] = useState(false);
  const view = parseGoalPlan(workNotes);
  if (!view) return null;

  const doneCount = view.steps.filter((s) => s.done).length;
  const hasDetails =
    view.steps.length > 0 || view.criteria.length > 0 || view.skip.length > 0;

  return (
    <div
      className={`goal-plan-bar ${view.kind === "plan" ? "is-plan" : "is-goal"}`}
    >
      <div className="goal-plan-head">
        <span className="goal-plan-badge">
          {view.kind === "plan" ? (
            <ClipboardList size={14} aria-hidden="true" />
          ) : (
            <Target size={14} aria-hidden="true" />
          )}
          {view.kind === "plan"
            ? t("chat.goalPlan.planBadge")
            : view.verified
              ? t("chat.goalPlan.goalVerified")
              : view.done
                ? t("chat.goalPlan.goalDone")
                : t("chat.goalPlan.goalBadge")}
        </span>
        <span className="goal-plan-title">{view.title}</span>
        {view.steps.length > 0 ? (
          <span className="goal-plan-meta">
            {t("chat.goalPlan.stepsProgress", {
              done: doneCount,
              total: view.steps.length,
            })}
          </span>
        ) : null}
        {view.criteria.length > 0 ? (
          <span className="goal-plan-meta">
            {t("chat.goalPlan.criteriaCount", { n: view.criteria.length })}
          </span>
        ) : null}
        {hasDetails ? (
          <RowButton
            className="goal-plan-toggle"
            aria-expanded={expanded}
            onClick={() => setExpanded((v) => !v)}
          >
            {expanded ? (
              <>
                <ChevronUp size={14} aria-hidden="true" />
                {t("chat.goalPlan.hideDetails")}
              </>
            ) : (
              <>
                <ChevronDown size={14} aria-hidden="true" />
                {t("chat.goalPlan.details")}
              </>
            )}
          </RowButton>
        ) : null}
      </div>

      {expanded && hasDetails ? (
        <div className="goal-plan-body">
          {view.criteria.length > 0 ? (
            <div className="goal-plan-section">
              <p className="goal-plan-sec-title">
                {t("chat.goalPlan.criteriaHeading")}
              </p>
              <ul>
                {view.criteria.map((c) => (
                  <li key={c}>{c}</li>
                ))}
              </ul>
            </div>
          ) : null}
          {view.skip.length > 0 ? (
            <div className="goal-plan-section">
              <p className="goal-plan-sec-title">
                {t("chat.goalPlan.skipHeading")}
              </p>
              <ul>
                {view.skip.map((s) => (
                  <li key={s}>{s}</li>
                ))}
              </ul>
            </div>
          ) : null}
          {view.steps.length > 0 ? (
            <div className="goal-plan-section">
              <p className="goal-plan-sec-title">
                {t("chat.goalPlan.stepsHeading")}
              </p>
              <ul className="goal-plan-steps">
                {view.steps.map((s) => (
                  <li key={s.text} className={s.done ? "is-done" : undefined}>
                    {s.done ? (
                      <CheckCircle2 size={13} aria-hidden="true" />
                    ) : (
                      <Circle size={13} aria-hidden="true" />
                    )}
                    <span>{s.text}</span>
                  </li>
                ))}
              </ul>
            </div>
          ) : null}
        </div>
      ) : null}

      {view.kind === "plan" && !running ? (
        <div className="goal-plan-actions">
          <Button
            variant="primary"
            size="sm"
            onClick={() => onSend(PLAN_APPROVE)}
          >
            <Check size={14} aria-hidden="true" />
            {t("chat.goalPlan.approve")}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => onRevise(PLAN_CHANGE_PREFIX)}
          >
            {t("chat.goalPlan.revise")}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => onSend(PLAN_ABANDON)}
          >
            {t("chat.goalPlan.abandon")}
          </Button>
        </div>
      ) : null}
      {view.kind === "goal" && !view.done ? (
        <div className="goal-plan-actions">
          {running ? null : (
            <Button
              variant="primary"
              size="sm"
              onClick={() => onSend(goalAgain(view.title))}
            >
              {t("chat.goalPlan.goOn")}
            </Button>
          )}
          <Button
            variant="ghost"
            size="sm"
            onClick={() => onSend(GOAL_ABANDON)}
          >
            {t("chat.goalPlan.dropGoal")}
          </Button>
        </div>
      ) : null}
    </div>
  );
}
