import { t } from "../../i18n";
import type { ChatItem, ResumeTool, ToolState } from "../../lib/chatTypes";
import type { Status } from "../../ui/StatusPill";

/** The words of a tool line's state (FR-chat-12). */
export function stateLabel(s: ToolState): string {
  return t(`chat.steps.${s}`);
}

/** The pill colour of a state. */
export function stateStatus(s: ToolState): Status {
  switch (s) {
    case "waiting":
      return "wait";
    case "running":
      return "running";
    case "done":
      return "ok";
    case "failed":
    case "denied":
      return "error";
    case "stopped":
    case "unknown":
      return "untested";
  }
}

/** The arguments in one short line: `{"a":1}` becomes `a: 1`. */
export function argLine(args: unknown, max = 72): string {
  let text: string;
  if (args && typeof args === "object" && !Array.isArray(args)) {
    text = Object.entries(args as Record<string, unknown>)
      .map(([k, v]) => `${k}: ${typeof v === "string" ? v : JSON.stringify(v)}`)
      .join(t("chat.steps.argSep"));
  } else {
    text = args === null || args === undefined ? "" : JSON.stringify(args);
  }
  text = text.replace(/\s+/g, " ").trim();
  return text.length > max ? `${text.slice(0, max)}…` : text;
}

/** 「顯示步驟（N）」 / 「收起步驟」. */
export function stepsLabel(n: number, open: boolean): string {
  return open ? t("chat.steps.hide") : t("chat.steps.show", { n });
}

/** The tool the last turn is running now, for the line above the box (FR-chat-13). */
export function runningTool(items: ChatItem[]): string | null {
  for (let n = items.length - 1; n >= 0; n--) {
    const i = items[n];
    if (i?.kind !== "bot") continue;
    if (i.status !== "running") return null;
    return (i.steps ?? []).find((s) => s.state === "running")?.name ?? null;
  }
  return null;
}

/** Whether the running turn waits at a card for the user's decision. */
export function waitingForYou(items: ChatItem[]): boolean {
  return waitingCard(items) !== null;
}

/** What the running turn waits at, for the words by the face. */
export function waitingCard(items: ChatItem[]): "ask" | "decide" | null {
  let at = items.length - 1;
  while (at >= 0 && items[at]?.kind !== "bot") at--;
  const last = items[at];
  // the card is drawn only under the last message: with the person's own message
  // below it nothing can be answered, and the face must not say it waits
  if (items.slice(at + 1).some((i) => i.kind === "user")) return null;
  if (last?.kind !== "bot" || last.status !== "running" || !last.card)
    return null;
  return last.card.kind === "ask" ? "ask" : "decide";
}

/** One line of the 繼續 card for a tool that did not finish. */
export function resumeLine(tool: ResumeTool): string {
  return tool.state === "maybe"
    ? t("chat.steps.maybeDone", { name: tool.name })
    : t("chat.steps.notRun", { name: tool.name });
}

/** 「已經做了 8,000 步，要繼續嗎？」 */
export function limitTitle(steps: number): string {
  return t("chat.loop.limitTitle", { n: steps.toLocaleString("en-US") });
}

/** A, B, C for the methods of the stuck card. */
export function methodLetter(i: number): string {
  return String.fromCharCode(65 + i);
}

/** The result of a step, cut for a tooltip. */
export function resultTip(result: string | null, max = 400): string {
  if (!result) return "";
  return result.length > max ? `${result.slice(0, max)}…` : result;
}
