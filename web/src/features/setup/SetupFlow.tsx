import { type ReactNode, useCallback, useState } from "react";
import { useT } from "../../i18n";
import { api } from "../../lib/api";
import { Button } from "../../ui/Button";
import { ImportDialog } from "../../ui/ImportDialog";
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
  const t = useT();
  const [view, setView] = useState<Step>(step);
  const [bot, setBot] = useState(0);
  const [importing, setImporting] = useState(false);
  const [imported, setImported] = useState(false);
  const done = useCallback(() => finished(bot), [finished, bot]);
  // after an import from the old version the steps are done: on to the recovery key (FR-mig-1)
  const closeImport = () => {
    setImporting(false);
    if (!imported) return;
    api
      .bots()
      .then((b) => {
        setBot(b[0]?.id ?? 0);
        setView(4);
      })
      .catch(() => undefined);
  };
  return (
    <SetupFrame step={view}>
      {view === 1 && passwordStep}
      {view === 2 && (
        <>
          <StepModel next={() => setView(3)} />
          <div className="setup-import">
            <Button onClick={() => setImporting(true)}>
              {t("oldImport.open")}
            </Button>
          </div>
        </>
      )}
      {importing ? (
        <ImportDialog onClose={closeImport} done={() => setImported(true)} />
      ) : null}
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
