import { Globe, Puzzle, Wrench } from "lucide-react";
import { useState } from "react";
import type { Key } from "../../i18n";
import { t, useT } from "../../i18n";
import { openBrowserLive } from "../../lib/browserLiveStore";
import type { StepLine } from "../../lib/chatTypes";
import { StatusPill } from "../../ui/StatusPill";
import { RuleProposeStep } from "./RuleProposeStep";
import { SkillSaveStep } from "./SkillSaveStep";
import { StepResult } from "./StepResult";
import { argLine, resultTip, stateLabel, stateStatus } from "./steps";
import "./loop.css";
import { RowButton } from "../../ui/RowButton";

/**
 * The steps of a turn, one line per tool: its state, name and arguments.
 * Hovering a line shows the result; a click opens it under the line.
 */
export function Steps({
  steps,
  threadId,
}: {
  steps: StepLine[];
  threadId?: number | null;
}) {
  useT();
  const [open, setOpen] = useState<string | null>(null);
  return (
    <ul className="steps" aria-label={t("chat.steps.label")}>
      {steps.map((s) => (
        <li key={s.id} className="step" data-state={s.state}>
          {s.detail?.kind === "skill" ? (
            <SkillLine step={s} />
          ) : s.detail?.kind === "skill_save" ? (
            <SkillSaveStep
              pendingId={s.detail.pending_id}
              name={s.detail.skill}
            />
          ) : s.detail?.kind === "rule_propose" ? (
            <RuleProposeStep ruleId={s.detail.rule_id} why={s.detail.why} />
          ) : (
            <RowButton
              className="step-line"
              title={resultTip(s.result)}
              aria-expanded={open === s.id}
              onClick={() => setOpen(open === s.id ? null : s.id)}
            >
              <Wrench size={13} />
              <StatusPill status={stateStatus(s.state)}>
                {stateLabel(s.state)}
              </StatusPill>
              <b>{s.name}</b>
              {s.decision ? (
                <span className="step-decision">
                  {t(`gate.decision.${s.decision}` as Key)}
                </span>
              ) : null}
              <span className="step-args">{argLine(s.args)}</span>
            </RowButton>
          )}
          {s.name === "browser" && s.state === "running" ? (
            <RowButton className="step-live" onClick={openBrowserLive}>
              <Globe size={13} aria-hidden="true" />
              {t("threads.live.open")}
            </RowButton>
          ) : null}
          {open === s.id ? <StepResult step={s} threadId={threadId} /> : null}
        </li>
      ))}
    </ul>
  );
}

/** A use_skill call: 「用了技能 xlsx」 with the puzzle icon; a click opens the skill's page (FR-skill-13). */
function SkillLine({ step }: { step: StepLine }) {
  const d = step.detail;
  if (d?.kind !== "skill") return null;
  return (
    <a
      className="step-line step-skill"
      href={`#/manage/skills/${d.skill_id}`}
      title={t("skills.open")}
    >
      <Puzzle size={13} />
      <b>{t("skills.used", { name: d.skill })}</b>
    </a>
  );
}
