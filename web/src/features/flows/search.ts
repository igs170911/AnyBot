import type { FlowNode, Graph, NodeId } from "../../lib/api/flows";
import { type BotName, cardText } from "./cardText";
import { CARD_H, CARD_W, type Pt } from "./geometry";

export type Match = { kind: "card" | "note"; id: NodeId; center: Pt };

function cardWords(n: FlowNode, bots: BotName[]): string {
  const own = [
    "text" in n ? n.text : "",
    "task" in n ? n.task : "",
    "prompt" in n ? n.prompt : "",
    "condition" in n ? n.condition : "",
    "system" in n ? n.system : "",
  ];
  const c = cardText(n, bots);
  return [...own, c.title, c.sub].join("\n");
}

/** Cards and notes whose words hold `q`, top to bottom, then left to right (FR-wf-1). */
export function findAll(g: Graph, q: string, bots: BotName[]): Match[] {
  const needle = q.trim().toLowerCase();
  if (!needle) return [];
  const cards: Match[] = g.nodes
    .filter((n) => cardWords(n, bots).toLowerCase().includes(needle))
    .map((n) => ({
      kind: "card",
      id: n.id,
      center: { x: n.x + CARD_W / 2, y: n.y + CARD_H / 2 },
    }));
  const notes: Match[] = g.notes
    .filter((n) => n.text.toLowerCase().includes(needle))
    .map((n) => ({
      kind: "note",
      id: n.id,
      center: { x: n.x + n.w / 2, y: n.y + n.h / 2 },
    }));
  return [...cards, ...notes].sort(
    (a, b) => a.center.y - b.center.y || a.center.x - b.center.x,
  );
}
