import { type ReactNode, useCallback, useState } from "react";
import { SetupFrame, type Step } from "./SetupFrame";
import { StepBot } from "./StepBot";
import { StepKey } from "./StepKey";
import { StepModel } from "./StepModel";

/**
 * The three first-run steps, then the recovery key (FR-set-29). `step` is
 * what the server worked out from the data; going back only looks, it never
 * deletes what was saved.
 */
export function SetupFlow({
  step,
  passwordStep,
  finished,
}: {
  step: 1 | 2 | 3;
  /** The set-password form (step 1), made by the page that owns logins. */
  passwordStep: ReactNode;
  /** Called with the new Bot's id once it exists and the key was shown. */
  finished: (botId: number) => void;
}) {
  const [view, setView] = useState<Step>(step);
  const [bot, setBot] = useState(0);
  const done = useCallback(() => finished(bot), [finished, bot]);
  return (
    <SetupFrame step={view}>
      {view === 1 && passwordStep}
      {view === 2 && <StepModel next={() => setView(3)} />}
      {view === 3 && (
        <StepBot
          back={() => setView(2)}
          finished={(id) => {
            setBot(id);
            setView(4);
          }}
        />
      )}
      {view === 4 && <StepKey done={done} />}
    </SetupFrame>
  );
}
