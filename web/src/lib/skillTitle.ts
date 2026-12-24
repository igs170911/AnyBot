/** What a built-in skill is called where a person reads it; the name is what the Bot and `/` use. */
import { type Key, t } from "../i18n";
import type { SkillInfo } from "./api";

/** 「Word 文件」 for the built-in `docx`; any other skill, and one the person made, keeps its name. */
export function skillTitle(s: Pick<SkillInfo, "name" | "source">): string {
  if (s.source !== "builtin") return s.name;
  const key = `skills.builtin.${s.name}`;
  const text = t(key as Key);
  return text === key ? s.name : text;
}
