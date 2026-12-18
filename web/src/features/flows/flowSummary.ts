import type { Bot } from "../../lib/api";
import type {
  Flow,
  FlowListPage,
  FlowListQuery,
  TriggerKind,
} from "../../lib/api/flows";

/** Bot ids referenced by a workflow (server summary when present, graph fallback otherwise). */
export function botIdsOf(f: Flow): number[] {
  if (f.bot_ids) return f.bot_ids;
  const out: number[] = [];
  const add = (id: number | null | undefined) => {
    if (typeof id === "number" && !out.includes(id)) out.push(id);
  };
  for (const n of f.graph.nodes) {
    if (n.type === "bot") add(n.bot);
    else if (n.type === "check" && n.judge.by === "bot") add(n.judge.bot);
    else if (n.type === "output") add(n.bot);
  }
  return out;
}

/** Non-trigger card count of a workflow. */
export function stepCountOf(f: Flow): number {
  if (typeof f.step_count === "number") return f.step_count;
  return f.graph.nodes.filter((n) => n.type !== "trigger").length;
}

/** Trigger kind of a workflow. */
export function triggerOf(f: Flow): TriggerKind {
  if (f.trigger_kind) return f.trigger_kind;
  const trig = f.graph.nodes.find((n) => n.type === "trigger");
  if (trig?.type === "trigger" && trig.on) return trig.on;
  return "manual";
}

export type FlowGroup = {
  key: string;
  bot: Bot | null;
  flows: Flow[];
};

/** Group workflows by their primary Bot, placing unassigned workflows last. */
export function groupFlowsByBot(flows: Flow[], bots: Bot[]): FlowGroup[] {
  const byId = new Map(bots.map((b) => [b.id, b]));
  const map = new Map<string, FlowGroup>();
  for (const f of flows) {
    const primaryId = botIdsOf(f)[0];
    const bot = primaryId !== undefined ? (byId.get(primaryId) ?? null) : null;
    const key = bot ? String(bot.id) : "none";
    const existing = map.get(key);
    if (existing) existing.flows.push(f);
    else map.set(key, { key, bot, flows: [f] });
  }
  const botOrder = new Map(bots.map((b, i) => [b.id, i]));
  return [...map.values()].sort((a, b) => {
    if (a.bot && !b.bot) return -1;
    if (!a.bot && b.bot) return 1;
    if (a.bot && b.bot) {
      return (
        (botOrder.get(a.bot.id) ?? Number.MAX_SAFE_INTEGER) -
        (botOrder.get(b.bot.id) ?? Number.MAX_SAFE_INTEGER)
      );
    }
    return 0;
  });
}

/** Client-side equivalent of `GET /api/flows` filtering and pagination (used for legacy mocks & PhoneFlows). */
export function applyClientFilter(
  all: Flow[],
  query: FlowListQuery,
): FlowListPage {
  const q = query.q?.trim().toLowerCase() ?? "";
  const trigger =
    query.trigger && query.trigger !== "all" ? query.trigger : null;
  const botCounts: Record<string, number> = {};
  let unassigned = 0;

  const base = all.filter((f) => {
    if (q && !f.name.toLowerCase().includes(q)) return false;
    if (trigger && triggerOf(f) !== trigger) return false;
    const ids = botIdsOf(f);
    if (ids.length === 0) unassigned += 1;
    else {
      for (const id of ids) {
        const k = String(id);
        botCounts[k] = (botCounts[k] ?? 0) + 1;
      }
    }
    return true;
  });

  const botFilter = query.bot_id ?? "all";
  const filtered = base.filter((f) => {
    if (botFilter === "all") return true;
    const ids = botIdsOf(f);
    if (botFilter === "none") return ids.length === 0;
    return ids.includes(Number(botFilter));
  });

  const pageSize = Math.max(1, query.page_size ?? 20);
  const totalPages = Math.max(1, Math.ceil(filtered.length / pageSize));
  const page = Math.min(Math.max(1, query.page ?? 1), totalPages);
  const start = (page - 1) * pageSize;

  return {
    flows: filtered.slice(start, start + pageSize),
    total: filtered.length,
    all_total: all.length,
    page,
    page_size: pageSize,
    bot_counts: botCounts,
    unassigned_count: unassigned,
    server_paged: false,
  };
}

/** Compact page number sequence with ellipsis gaps for large page counts. */
export function pageNumbers(
  current: number,
  totalPages: number,
): (number | "gap")[] {
  if (totalPages <= 7) {
    return [...Array(totalPages).keys()].map((i) => i + 1);
  }
  const keep = new Set<number>([
    1,
    totalPages,
    current - 1,
    current,
    current + 1,
  ]);
  const sorted = [...keep]
    .filter((p) => p >= 1 && p <= totalPages)
    .sort((a, b) => a - b);
  const out: (number | "gap")[] = [];
  for (let i = 0; i < sorted.length; i++) {
    if (i > 0 && sorted[i] - sorted[i - 1] > 1) out.push("gap");
    out.push(sorted[i]);
  }
  return out;
}
