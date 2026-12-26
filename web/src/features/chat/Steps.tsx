import { MessagesSquare, Puzzle, Wrench } from "lucide-react";
import { useState } from "react";
import type { Key } from "../../i18n";
import { t, useT } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { toolName } from "../../lib/toolName";
import { Markdown } from "../../ui/markdown/Markdown";
import { StatusPill } from "../../ui/StatusPill";
import { BotLink } from "./BotLink";
import { SkillSaveStep } from "./SkillSaveStep";
import { StepResult } from "./StepResult";
import { argLine, resultTip, stateLabel, stateStatus } from "./stepState";
import type { TrailPart } from "./turnParts";
import "./loop.css";
import { RowButton } from "../../ui/RowButton";

/**
 * How a turn got to its answer, in order: what the Bot said on the way, and one line per tool
 * (its state, name and arguments). Hovering a tool line shows the result; a click opens it.
 */
export function Steps({
  parts,
  threadId,
}: {
  parts: TrailPart[];
  threadId?: number | null;
}) {
  useT();
  const [open, setOpen] = useState<string | null>(null);
  return (
    <ul className="steps" aria-label={t("chat.steps.label")}>
      {parts.map((p) =>
        p.kind === "say" ? (
          <li key={p.key} className="step-say">
            <Markdown text={p.text} />
          </li>
        ) : (
          <StepRow
            key={p.step.id}
            s={p.step}
            open={open}
            setOpen={setOpen}
            threadId={threadId}
          />
        ),
      )}
    </ul>
  );
}

function StepRow({
  s,
  open,
  setOpen,
  threadId,
}: {
  s: StepLine;
  open: string | null;
  setOpen: (id: string | null) => void;
  threadId?: number | null;
}) {
  return (
    <li className="step" data-state={s.state}>
      {s.detail?.kind === "asked_bot" ? (
        <AskLine step={s} />
      ) : s.detail?.kind === "skill" ? (
        <SkillLine step={s} />
      ) : s.detail?.kind === "skill_save" ? (
        <SkillSaveStep pendingId={s.detail.pending_id} name={s.detail.skill} />
      ) : (
        <RowButton
          className="step-line"
          // the name in the program, for a rule or a report
          title={[s.name, resultTip(s.result)].filter(Boolean).join("\n")}
          aria-expanded={open === s.id}
          onClick={() => setOpen(open === s.id ? null : s.id)}
        >
          <Wrench size={13} />
          <StatusPill status={stateStatus(s.state)}>
            {stateLabel(s.state)}
          </StatusPill>
          <b>{toolName(s.name)}</b>
          {s.decision ? (
            <span className="step-decision">
              {t(`gate.decision.${s.decision}` as Key)}
            </span>
          ) : null}
          <span className="step-args">{argLine(s.args)}</span>
        </RowButton>
      )}
      {open === s.id ? <StepResult step={s} threadId={threadId} /> : null}
    </li>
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
      <b>{t(d.helper ? "chat.steps.helper" : "chat.steps.asked")}</b>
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
