/** What a tool is called where a person reads it: what it does, not the name in the program. */
import { type Key, t } from "../i18n";

/** The text of `key`, or `null` when there is no such text. */
function known(key: string): string | null {
  const text = t(key as Key);
  return text === key ? null : text;
}

/** 「上網搜尋」 for `web_search`; `github · list_issues` for a connected server's; else its own name. */
export function toolName(name: string): string {
  const text = known(`chat.steps.tool.${name}`) ?? known(`gate.tool.${name}`);
  // the approval card has these in the middle of a sentence; here one starts the line
  if (text) return text.charAt(0).toUpperCase() + text.slice(1);
  const mcp = /^mcp__(.+?)__(.+)$/.exec(name);
  return mcp ? `${mcp[1]} · ${mcp[2]}` : name;
}

/** Whether [`toolName`] has words of its own for this tool. */
export function hasToolName(name: string): boolean {
  return toolName(name) !== name;
}
