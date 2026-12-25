import { type Key, t } from "../../i18n";
import type { Bot, BotTemplate } from "../../lib/api";

/** The templates that have three starters of their own. */
const TEMPLATES = ["research", "writing", "computer", "support", "dev"];

/** The three starters of a conversation that works in a project. */
export const projectSuggestions = (): string[] => [
  t("chat.suggest.project1"),
  t("chat.suggest.project2"),
  t("chat.suggest.project3"),
];

/**
 * The template a Bot started from, found by its description: a Bot does not
 * remember the template, but it starts with the template's description.
 * The blank template counts as none.
 */
export function templateOf(
  bot: Pick<Bot, "description">,
  templates: BotTemplate[],
): string | null {
  const t = templates.find((x) => x.description === bot.description);
  return t && t.id !== "blank" ? t.id : null;
}

/** Exactly three chips: the template's, or the generic ones. What needs a word more is marked for `fillIn`. */
export function pickSuggestions(templateId: string | null): string[] {
  const id = templateId && TEMPLATES.includes(templateId) ? templateId : "d";
  return [1, 2, 3].map((n) => t(`chat.suggest.${id}${n}` as Key));
}

/**
 * The line under 「嗨，我是…」: the Bot's own description, or a default one
 * when it has none or still carries the blank template's placeholder.
 */
export function introLine(
  bot: Pick<Bot, "description">,
  templates: BotTemplate[] = [],
): string {
  const d = bot.description.trim();
  const placeholder = templates.some(
    (t) => t.id === "blank" && t.description === d,
  );
  return d && !placeholder
    ? t("chat.intro", { desc: d })
    : t("chat.introDefault");
}
