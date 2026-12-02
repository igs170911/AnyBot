import { Wrench } from "lucide-react";
import { useState } from "react";
import type { Key } from "../../i18n";
import { t } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { StatusPill } from "../../ui/StatusPill";
import { argLine, resultTip, STATE_LABEL, stateStatus } from "./steps";
import "./loop.css";

/**
 * The steps of a turn, one line per tool: its state, name and arguments.
 * Hovering a line shows the result; a click opens it under the line.
 */
export function Steps({ steps }: { steps: StepLine[] }) {
  const [open, setOpen] = useState<string | null>(null);
  return (
    <ul className="steps" aria-label="步驟">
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
              {STATE_LABEL[s.state]}
            </StatusPill>
            <b>{s.name}</b>
            {s.decision ? (
              <span className="step-decision">
                {t(`gate.decision.${s.decision}` as Key)}
              </span>
            ) : null}
            <span className="step-args">{argLine(s.args)}</span>
          </button>
          {open === s.id && s.result ? (
            <pre className="step-result">{s.result}</pre>
          ) : null}
        </li>
      ))}
    </ul>
  );
}
