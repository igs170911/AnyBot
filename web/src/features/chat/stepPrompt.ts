import { t } from "../../i18n";
import type { StepPrompt } from "../../lib/api";

/** One part of a prompt message as a line of text. */
function partText(p: Record<string, unknown>): string {
  const str = (k: string) => (typeof p[k] === "string" ? (p[k] as string) : "");
  switch (p.type) {
    case "text":
    case "thinking":
      return str("text");
    case "tool_use":
      return `${str("name")} ${JSON.stringify(p.args ?? null)}`;
    case "tool_result":
      return str("text");
    case "expired":
      // kept 30 days, then only the event stays (FR-act-6)
      return t("stepResult.expired");
    case "image":
      return `[image ${str("name")}]`;
    default:
      return "";
  }
}

/** The whole prompt of a step as plain text: each message under its role. */
export function promptText(p: StepPrompt): string {
  return p.messages
    .map((m) => {
      const body = m.parts
        .map(partText)
        .filter((s) => s !== "")
        .join("\n");
      return `[${m.role}]\n${body}`;
    })
    .join("\n\n");
}
