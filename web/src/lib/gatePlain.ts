/** What a call that needs permission is about to do, in plain words: what the approval card says first. */

import { type Key, t } from "../i18n";
import type { ApprovalCardData } from "./chatTypes";
import { categoryText } from "./gateText";

export type Doing = {
  /** The sentence of the card: 「研究助理 想改這個檔案」. */
  title: string;
  /** The same as a question, where the Bot's name stands beside it: 「要改這個檔案，可以嗎？」. */
  ask: string;
  /** What it is done to: the command, the path, the site; `null` when the sentence says it all. */
  object: string | null;
  /** The call as it was made, when the two above do not show all of it. */
  raw: string | null;
};

/** Text off a page goes into the sentence: long enough for a button, too short to add a sentence of its own. */
const TEXT_MAX = 30;

type Action = ApprovalCardData["actions"][number];

/** The action the card is about: the command itself, not the files in it; else the first one that has to be asked. */
export function mainAction(card: ApprovalCardData): Action | null {
  return (
    card.actions.find((a) => a.category === "command") ??
    card.actions.find((a) => a.outcome !== "allow") ??
    card.actions[0] ??
    null
  );
}

/** The other things in the call that have to be asked: files a command touches, and each command of a line of several. */
export function otherActions(card: ApprovalCardData): Action[] {
  const main = mainAction(card);
  const several =
    card.actions.filter((a) => a.category === "command").length > 1;
  return card.actions.filter(
    (a) => a.outcome !== "allow" && (several || a !== main),
  );
}

/** The text of `key`, or `null` when there is no such text. */
function known(key: string, params: Record<string, string>): string | null {
  const text = t(key as Key, params);
  return text === key ? null : text;
}

/** `web_search {"query":"x"}` as lines a person reads: `query: x`. */
function argLines(tool: string, shown: string): string | null {
  if (shown === tool) return null;
  if (!shown.startsWith(`${tool} `)) return shown;
  try {
    const args: unknown = JSON.parse(shown.slice(tool.length + 1));
    if (typeof args !== "object" || args === null) return shown;
    return Object.entries(args)
      .map(([k, v]) => `${k}: ${typeof v === "string" ? v : JSON.stringify(v)}`)
      .join("\n");
  } catch {
    return shown;
  }
}

function words(card: ApprovalCardData, a: Action): string {
  const text = (a.text ?? "").replace(/\s+/g, " ").trim();
  const params = {
    target: a.target,
    text: text.length > TEXT_MAX ? `${text.slice(0, TEXT_MAX)}…` : text,
  };
  if (a.category === "tool")
    return (
      known(`gate.tool.${a.target}`, {}) ??
      t("gate.doing.tool", { name: a.target || card.tool })
    );
  // some tools say it better than the kind of access: sending a file is more than reading it
  if (a.category === "file") {
    const own = known(`gate.tool.${card.tool}`, {});
    if (own) return own;
  }
  const key = `gate.doing.${a.category}_${a.action}`;
  return (
    (text ? known(`${key}_text`, params) : null) ??
    known(key, params) ??
    t("gate.doing.other", { what: categoryText(a.category) })
  );
}

function objectOf(card: ApprovalCardData, a: Action): string | null {
  switch (a.category) {
    case "command":
      return card.shown;
    case "tool":
      return argLines(card.tool, card.shown);
    case "bot":
      return null;
    default:
      return a.target || card.shown;
  }
}

export function plainDoing(card: ApprovalCardData, bot: string): Doing {
  const a = mainAction(card);
  const doing = a ? words(card, a) : t("gate.doing.tool", { name: card.tool });
  const object = a ? objectOf(card, a) : card.shown;
  // a command is shown whole, and a tool with all of its arguments
  const whole = !a || a.category === "command" || a.category === "tool";
  return {
    title: t("gate.card.title", { bot, doing }),
    ask: t("gate.card.ask", { doing }),
    object,
    // `a.md` under `/w/a.md` tells nothing new
    raw: whole || object?.endsWith(card.shown) ? null : card.shown,
  };
}
