import { useMemo } from "react";
import { t } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { openScreenLive } from "../../lib/liveStore";
import { screenLiveApi } from "../../lib/screenLive";
import { useMachines } from "../../lib/useMachines";
import { useThreadScreen } from "../../lib/useThreadScreen";

/** What the status line above the input says and offers while the Bot is at a screen (FR-scr-14, FR-scr-15). */
export type ScreenLine = {
  /** The person drives the screen: the line says so, and 「交還給 Bot」 shows. */
  driving: boolean;
  /** The line when the person drives; otherwise nothing is overridden. */
  text?: string;
  /** Open the drawer on this screen (a click on the status text). */
  open?: () => void;
  /** 「我來操作」: take the screen and show it. */
  take?: () => void;
  /** 「交還給 Bot」. */
  giveBack?: () => void;
};

/** The ref a computer step names (`host` when it names none). */
function refOf(step: StepLine | null): string {
  const v = (step?.args as Record<string, unknown> | null)?.machine;
  return typeof v === "string" && v !== "" ? v : "host";
}

/**
 * The state of the screen line: the machine the conversation holds the screen of (the server says),
 * else the one the running computer step names.
 */
export function useScreenLine(
  threadId: number | null,
  step: StepLine | null,
): ScreenLine {
  const atScreen = step?.name === "computer";
  const held = useThreadScreen(threadId, step?.id ?? null);
  const machines = useMachines();
  return useMemo(() => {
    const named = machines.find((m) => m.ref === refOf(step));
    const machine = held?.machine
      ? { id: held.machine.id, name: held.machine.name }
      : atScreen && named
        ? { id: named.id, name: named.alias || named.name }
        : null;
    if (!machine) return { driving: false };
    if (held?.taken)
      return {
        driving: true,
        text: t("chat.status.driving", { machine: machine.name }),
        giveBack: () => void screenLiveApi.take(machine.id, false),
      };
    if (!atScreen) return { driving: false };
    return {
      driving: false,
      open: () => openScreenLive(machine.id),
      take: () => {
        void screenLiveApi.take(machine.id, true);
        openScreenLive(machine.id);
      },
    };
  }, [held, machines, step, atScreen]);
}
