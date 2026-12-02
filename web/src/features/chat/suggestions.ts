import type { Bot, BotTemplate } from "../../lib/api";

/** Three things to try when the Bot has no template of its own. */
export const DEFAULT_SUGGESTIONS = [
  "你可以幫我做什麼？",
  "幫我想三個點子",
  "幫我整理今天要做的事",
];

/** Three starters per template, in the words a user would type. */
const BY_TEMPLATE: Record<string, string[]> = {
  research: [
    "幫我查這個主題的最新進展",
    "比較兩個方案的優缺點",
    "把這篇文章整理成三個重點",
  ],
  writing: ["幫我潤一下這段文字", "給我五個標題的點子", "把這段改得更簡潔"],
  computer: [
    "幫我看看下載資料夾裡有什麼",
    "把桌面上的檔案整理好",
    "找出最大的幾個檔案",
  ],
  support: [
    "幫我回覆一則客人的抱怨",
    "把這段話改得親切一點",
    "寫一則常見問題的答覆",
  ],
  dev: ["幫我看這段程式哪裡有問題", "解釋這個函式在做什麼", "幫我寫一個測試"],
};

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

/** Exactly three chips: the template's, or the generic ones. */
export function pickSuggestions(templateId: string | null): string[] {
  return (templateId && BY_TEMPLATE[templateId]) || DEFAULT_SUGGESTIONS;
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
  return d && !placeholder ? `${d}。試試看：` : "有什麼想聊的都可以。試試看：";
}
