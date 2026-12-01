import { type ReactNode, useState } from "react";
import { SetupFrame } from "./SetupFrame";
import { StepBot } from "./StepBot";
import { StepModel } from "./StepModel";

/**
 * The three first-run steps. `step` is what the server worked out from the
 * data; going back only looks, it never deletes what was saved.
 */
export function SetupPage({
  step,
  passwordStep,
  finished,
}: {
  step: 1 | 2 | 3;
  /** The set-password form (step 1), made by the page that owns logins. */
  passwordStep: ReactNode;
  /** Called with the new Bot's id once it exists. */
  finished: (botId: number) => void;
}) {
  const [view, setView] = useState(step);
  return (
    <SetupFrame step={view}>
      {view === 1 && passwordStep}
      {view === 2 && <StepModel next={() => setView(3)} />}
      {view === 3 && <StepBot back={() => setView(2)} finished={finished} />}
    </SetupFrame>
  );
}
