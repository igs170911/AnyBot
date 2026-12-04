import { Monitor } from "lucide-react";
import { t } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { openScreenLive } from "../../lib/liveStore";
import { useMachines } from "../../lib/useMachines";
import { RowButton } from "../../ui/RowButton";

/** 「打開即時畫面」 under a computer step that is running: the screen it works on, in the drawer. */
export function ScreenStepLink({ step }: { step: StepLine }) {
  const machines = useMachines();
  const v = (step.args as Record<string, unknown> | null)?.machine;
  const ref = typeof v === "string" && v !== "" ? v : "host";
  const machine = machines.find((m) => m.ref === ref);
  if (!machine) return null;
  return (
    <RowButton className="step-live" onClick={() => openScreenLive(machine.id)}>
      <Monitor size={13} aria-hidden="true" />
      {t("threads.live.open")}
    </RowButton>
  );
}
