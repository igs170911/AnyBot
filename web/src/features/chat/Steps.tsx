import { Globe, MessagesSquare, Puzzle, Wrench } from "lucide-react";
import { useState } from "react";
import type { Key } from "../../i18n";
import { t, useT } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { openBrowserLive } from "../../lib/liveStore";
import { StatusPill } from "../../ui/StatusPill";
import { BotLink } from "./BotLink";
import { ScreenStepLink } from "./ScreenStepLink";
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
          {s.detail?.kind === "asked_bot" ? (
            <AskLine step={s} />
          ) : s.detail?.kind === "skill" ? (
            <SkillLine step={s} />
          ) : s.detail?.kind === "skill_save" ? (
            <SkillSaveStep
              pendingId={s.detail.pending_id}
              name={s.detail.skill}
            />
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
          {s.name === "computer" && s.state === "running" ? (
            <ScreenStepLink step={s} />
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

/** An ask_bot call: 「問了 @乙」; the tag opens the conversation that Bot answered in (FR-ask-3). */
function AskLine({ step }: { step: StepLine }) {
  const d = step.detail;
  if (d?.kind !== "asked_bot") return null;
  const args = (step.args ?? {}) as { bot?: string; question?: string };
  return (
    <div className="step-line step-ask">
      <MessagesSquare size={13} aria-hidden="true" />
      <StatusPill status={stateStatus(step.state)}>
        {stateLabel(step.state)}
      </StatusPill>
      <b>{t("chat.steps.asked")}</b>
      <BotLink
        id={d.bot_id}
        name={args.bot ?? ""}
        thread={d.thread_id}
        seq={d.seq}
      />
      <span className="step-args">{args.question ?? ""}</span>
    </div>
  );
}
