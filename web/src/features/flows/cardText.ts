import {
  Bot as BotIcon,
  CirclePlay,
  Hand,
  type LucideIcon,
  MessageSquareText,
  Paperclip,
  Send,
  Sparkles,
  Split,
} from "lucide-react";
import { t } from "../../i18n";
import type { CardType, FlowNode } from "../../lib/api/flows";
import { repeatText } from "../../lib/scheduleRule";
import { TRIGGER_ICON, triggerName, triggerSub } from "./triggers";

export const KIND_ICON: Record<CardType, LucideIcon> = {
  trigger: CirclePlay,
  prompt: MessageSquareText,
  material: Paperclip,
  bot: BotIcon,
  model: Sparkles,
  check: Split,
  approve: Hand,
  output: Send,
};

/** A card's icon: a timed trigger shows a calendar clock. */
export function iconOf(n: FlowNode): LucideIcon {
  return n.type === "trigger"
    ? TRIGGER_ICON[n.on ?? "manual"]
    : KIND_ICON[n.type];
}

/** The rule of a timed trigger, or null. */
export function ruleOfNode(n: FlowNode) {
  return n.type === "trigger" && n.on === "schedule" && n.rule ? n.rule : null;
}

/** What the board knows of the Bots: their names (and faces, for the card). */
export type BotName = { id: number; name: string };

export type CardText = {
  title: string;
  sub: string;
  /** The Bot whose face the card shows. */
  bot?: number;
  /** Shown in red on the card: the Bot is gone. */
  error?: string;
};

const lines = (s: string) =>
  s
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean);

function words(s: string): { title: string; sub: string } {
  const [a, b] = lines(s);
  return { title: a ?? t("flows.noText"), sub: b ?? "" };
}

function botLine(id: number | null, bots: BotName[]): CardText {
  const b = bots.find((x) => x.id === id);
  if (b) return { title: "", sub: b.name, bot: b.id };
  if (!id) return { title: "", sub: t("flows.pickBot") };
  return { title: "", sub: "", error: t("flows.botGone") };
}

function output(
  n: Extract<FlowNode, { type: "output" }>,
  bots: BotName[],
): CardText {
  const ways: string[] = [];
  const b = bots.find((x) => x.id === n.bot);
  if (n.bot !== null) ways.push(t("flows.outChat", { name: b?.name ?? "?" }));
  if (n.notify) ways.push(t("flows.outNotify"));
  if (n.save) ways.push(t("flows.outSave"));
  const title = ways.length
    ? ways.join(t("flows.outJoin"))
    : t("flows.outNone");
  const error = n.bot !== null && !b ? t("flows.botGone") : undefined;
  return { title, sub: lines(n.text)[0] ?? "", error };
}

/** The two lines a card shows: its title and one line under it. */
export function cardText(n: FlowNode, bots: BotName[]): CardText {
  switch (n.type) {
    case "trigger": {
      if (n.on === "watch") {
        const url = n.watch?.url.trim().replace(/^https?:\/\//i, "");
        return { title: triggerName(n.on), sub: url || t("flows.watchNoUrl") };
      }
      const r = ruleOfNode(n);
      if (!r) return { title: triggerName(n.on), sub: triggerSub(n.on) };
      const time = r.freq === "minutes" ? "" : ` ${r.time ?? ""}`;
      // the next time is the card's to ask for (FlowCard)
      return { title: `${repeatText(r, t)}${time}`, sub: "" };
    }
    case "prompt":
      return words(n.text);
    case "material":
      return {
        title: n.files.length
          ? t("flows.files", { n: n.files.length })
          : t("flows.noFiles"),
        sub: "",
      };
    case "bot": {
      const who = botLine(n.bot, bots);
      return {
        ...who,
        title: lines(n.task)[0] ?? t("flows.noText"),
        sub: who.sub,
      };
    }
    case "model":
      return {
        title: lines(n.prompt)[0] ?? t("flows.noText"),
        sub: n.model || t("flows.pickModel"),
      };
    case "check": {
      const j = n.judge;
      const title = lines(n.condition)[0] ?? t("flows.noText");
      if (j.by === "model")
        return { title, sub: t("flows.judgeModel", { model: j.model }) };
      const who = botLine(j.bot, bots);
      const sub = who.bot ? t("flows.judgeBot", { name: who.sub }) : who.sub;
      return { title, sub, error: who.error };
    }
    case "approve":
      return words(n.prompt);
    case "output":
      return output(n, bots);
  }
}
