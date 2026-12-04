import { useMemo } from "react";
import { t } from "../../i18n";
import { browserLiveApi } from "../../lib/browserLive";
import type { StepLine } from "../../lib/chatTypes";
import { openLive } from "../../lib/liveStore";
import { screenLiveApi } from "../../lib/screenLive";
import { useThreadLive } from "../../lib/useThreadLive";

/** What the status line above the input says and offers about the Bot's picture (FR-scr-14, FR-scr-15). */
export type LiveLine = {
  /** The person drives the picture: the line says so, and 「交還給 Bot」 shows. */
  driving: boolean;
  /** The line when the person drives; otherwise nothing is overridden. */
  text?: string;
  /** Open the drawer (a click on the status text); only when the conversation has a picture. */
  open?: () => void;
  /** 「交還給 Bot」. */
  giveBack?: () => void;
};

/** The state of the status line, from what the server says the Bot's picture is (browser or screen alike). */
export function useLiveLine(
  threadId: number | null,
  step: StepLine | null,
): LiveLine {
  const live = useThreadLive(threadId, step?.id ?? null);
  return useMemo(() => {
    if (!live || live.kind === "none" || threadId === null)
      return { driving: false };
    if (!live.taken) return { driving: false, open: openLive };
    const giveBack =
      live.kind === "screen" && live.machine
        ? () => void screenLiveApi.take(live.machine?.id ?? 0, false)
        : () => void browserLiveApi.take(threadId, false);
    const text =
      live.kind === "screen"
        ? t("chat.status.driving", { machine: live.machine?.name ?? "" })
        : t("chat.status.drivingBrowser");
    return { driving: true, text, open: openLive, giveBack };
  }, [live, threadId]);
}
