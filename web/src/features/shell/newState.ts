import type { Bot, Provider } from "../../lib/api";

/** The model a new Bot gets when 「跟預設一樣」: the first model of the first service that has one. */
export function defaultModel(
  providers: Provider[],
): { provider: Provider; model: string } | null {
  for (const provider of providers) {
    const model = provider.models[0];
    if (model) return { provider, model };
  }
  return null;
}

/** FR-bot-6: a Bot's name is unique, ignoring case and spaces at the ends. */
export function nameTaken(bots: Bot[], name: string): boolean {
  const n = name.trim().toLowerCase();
  return n !== "" && bots.some((b) => b.name.trim().toLowerCase() === n);
}

/** Two members make a group; fewer cannot talk to each other. */
export const MIN_MEMBERS = 2;

export function canCreateGroup(members: number[]): boolean {
  return members.length >= MIN_MEMBERS;
}

/** The choice in the model list: "" is the default, else `<provider id>|<model>`. */
export function parseChoice(v: string): { id: number; model: string } | null {
  const at = v.indexOf("|");
  if (at < 0) return null;
  const id = Number(v.slice(0, at));
  return Number.isInteger(id) ? { id, model: v.slice(at + 1) } : null;
}
