import { Wrench } from "lucide-react";
import { useState } from "react";
import type { Key } from "../../i18n";
import { t, useT } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { StatusPill } from "../../ui/StatusPill";
import { StepResult } from "./StepResult";
import { argLine, resultTip, stateLabel, stateStatus } from "./steps";
import "./loop.css";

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
          <button
            type="button"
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
          </button>
          {open === s.id ? <StepResult step={s} threadId={threadId} /> : null}
        </li>
      ))}
    </ul>
  );
}
