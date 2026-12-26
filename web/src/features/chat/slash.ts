import { t } from "../../i18n";
import type { SlashSkill } from "../../lib/api";
import { asQuote } from "./quote";

/** The `/name` being typed at the very start of the box: what follows the slash. */
export type SlashQuery = { query: string };

/**
 * The 「/」 menu is open while the box starts with `/` and the caret is still
 * inside that first word (FR-chat-6): no space typed yet.
 */
export function slashQuery(text: string, caret: number): SlashQuery | null {
  const m = /^\/([^\s/]*)$/.exec(text.slice(0, caret));
  if (!m || text.slice(caret).split(/\s/)[0] !== "") return null;
  return { query: m[1] ?? "" };
}

/** `/btw` is answered beside the chat: it is no skill and never becomes a message. */
const BTW = "btw";
/** The commands that change how the Bot works come first in the menu. */
const FIRST = [BTW, "goal", "plan", "check", "review"];

/** What the 「/」 menu offers: `/btw`, then the Bot's skills (one of the same name gives way). */
export function withCommands(skills: SlashSkill[]): SlashSkill[] {
  const btw = {
    id: -1,
    name: BTW,
    description: t("chat.btw.about"),
    hint: t("chat.btw.hint"),
  };
  const rank = (s: SlashSkill) => {
    const at = FIRST.indexOf(s.name.toLowerCase());
    return at < 0 ? FIRST.length : at;
  };
  const rest = skills.filter((s) => s.name.toLowerCase() !== BTW);
  return [btw, ...rest].sort((a, b) => rank(a) - rank(b));
}

/** The skills, then the external agent's commands; one named like a command or skill of AnyBot gives way to it. */
export function withAgent(
  skills: SlashSkill[],
  agent: SlashSkill[],
): SlashSkill[] {
  const taken = new Set([...FIRST, ...skills.map((s) => s.name.toLowerCase())]);
  return [...skills, ...agent.filter((c) => !taken.has(c.name.toLowerCase()))];
}

/** The text starts with one of the commands, or with a skill of the Bot: it is no answer to its question. */
export function isCommand(text: string, skills: SlashSkill[]): boolean {
  const name = /^\/([^\s/]+)(?:\s|$)/.exec(text.trim())?.[1]?.toLowerCase();
  if (!name) return false;
  return (
    FIRST.includes(name) || skills.some((s) => s.name.toLowerCase() === name)
  );
}

/** What `/btw …` asks (empty when nothing follows it); null when the text is something else. */
export function btwQuestion(text: string): string | null {
  const m = /^\/btw(?:\s+([\s\S]*))?$/i.exec(text.trim());
  return m ? (m[1] ?? "").trim() : null;
}

/**
 * A reply with the message it answers. The quote stands in front, but after a `/command`: the server only
 * takes a command that starts the message.
 */
export function withQuote(typed: string, quoted: string): string {
  const quote = asQuote(quoted);
  return /^\/[^\s/]+(\s|$)/.test(typed)
    ? `${typed}\n\n${quote.trimEnd()}`
    : quote + typed;
}

/** The skills whose name contains what was typed, names that start with it first. */
export function matchSkills(skills: SlashSkill[], query: string): SlashSkill[] {
  const q = query.toLowerCase();
  const name = (s: SlashSkill) => s.name.toLowerCase();
  return [
    ...skills.filter((s) => name(s).startsWith(q)),
    ...skills.filter((s) => !name(s).startsWith(q) && name(s).includes(q)),
  ];
}

/** The box after a skill is picked: `/name ` and the caret after the space. */
export function applySlash(skill: SlashSkill): { text: string; caret: number } {
  const text = `/${skill.name} `;
  return { text, caret: text.length };
}
