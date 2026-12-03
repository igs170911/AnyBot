import type { SlashSkill } from "../../lib/api";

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
