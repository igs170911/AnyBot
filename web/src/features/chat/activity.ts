import { t } from "../../i18n";
import type { ChatItem, StepLine } from "../../lib/chatTypes";
import { codedText, codeOf } from "../../lib/codedText";
import { hasToolName, toolName } from "../../lib/toolName";
import { machineName } from "../../lib/useMachines";

/** The step the last turn is running now, if any. */
export function runningStep(items: ChatItem[]): StepLine | null {
  for (let n = items.length - 1; n >= 0; n--) {
    const i = items[n];
    if (i?.kind !== "bot") continue;
    if (i.status !== "running") return null;
    return (i.steps ?? []).find((s) => s.state === "running") ?? null;
  }
  return null;
}

const short = (s: string, max: number) =>
  s.length > max ? `${s.slice(0, max - 1)}…` : s;

/** The last part of a path, so the line stays short. */
const base = (p: string) => p.replace(/\/+$/, "").split("/").pop() || p;

function arg(args: unknown, key: string): string {
  const v = (args as Record<string, unknown> | null)?.[key];
  return typeof v === "string" ? v : "";
}

/** What the Bot is doing, in words, for the line next to its face. */
export function activityText(step: StepLine): string {
  // the step says itself what it waits for (「允許」 in the person's Chrome)
  if (step.live && codeOf(step.live)) return codedText(step.live);
  const a = step.args;
  switch (step.name) {
    case "shell":
      return t("chat.activity.shell", {
        cmd: short(arg(a, "command").replace(/\s+/g, " ").trim(), 48),
      });
    case "read_file":
      return t("chat.activity.read", { path: base(arg(a, "path")) });
    case "edit_file":
      return t("chat.activity.edit", { path: base(arg(a, "path")) });
    case "list_dir":
      return t("chat.activity.list", { path: base(arg(a, "path")) || "~" });
    case "search":
      return t("chat.activity.search", {
        pattern: short(arg(a, "pattern"), 32),
      });
    case "terminal":
      return t("chat.activity.terminal");
    case "computer":
      return t("chat.activity.screen", {
        machine: machineName(arg(a, "machine") || "host"),
      });
    default:
      return hasToolName(step.name)
        ? t("chat.activity.doing", { what: toolName(step.name) })
        : t("chat.activity.tool", { name: step.name });
  }
}

/** The one line that stands for the steps while they are folded away. */
export function stepsSummary(steps: StepLine[], said = 0): string {
  const n = steps.length;
  const run = steps.filter((s) => s.state === "running").length;
  const count = said
    ? t("chat.stepsLine.process", { n })
    : t("chat.stepsLine.count", { n });
  return run ? `${count} · ${t("chat.stepsLine.running", { n: run })}` : count;
}

/** How many kinds of work the folded line names before it says 「等」. */
const NAMED = 3;

/** What an answer took, in words: 「上網搜尋、讀網頁」, each kind once and the first few only. */
export function stepsDid(steps: StepLine[]): string {
  const kinds = [
    ...new Set(
      steps
        // a tool without words of its own says nothing to a person
        .filter((s) => hasToolName(s.name))
        .map((s) => toolName(s.name)),
    ),
  ];
  const list = kinds.slice(0, NAMED).join(t("common.listSep"));
  return kinds.length > NAMED ? t("chat.stepsLine.andMore", { list }) : list;
}
