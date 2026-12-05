import type { BrowserContext } from "@playwright/test";

/** A workflow like the design's 晨報: trigger, prompt, a Bot, a condition, waiting, outputs, sticky notes. */
export function morningGraph(bot: number) {
  return {
    nodes: [
      { id: 1, x: 0, y: 0, type: "trigger" },
      {
        id: 2,
        x: 0,
        y: 180,
        type: "prompt",
        text: "今天的主題\n育兒、親子、教養",
      },
      {
        id: 3,
        x: 330,
        y: 80,
        type: "bot",
        bot,
        task: "找 5 則熱門討論\n附連結",
        files: false,
      },
      {
        id: 4,
        x: 660,
        y: 80,
        type: "check",
        judge: { by: "bot", bot },
        condition: "每則都有連結？",
      },
      {
        id: 5,
        x: 990,
        y: 0,
        type: "output",
        bot: null,
        notify: true,
        save: false,
        text: "通知：缺連結「{結果}」",
      },
      {
        id: 6,
        x: 660,
        y: 300,
        type: "bot",
        bot,
        task: "寫成晨報\n條列 5 點",
        files: false,
      },
      { id: 7, x: 990, y: 300, type: "approve", prompt: "要寄出嗎？" },
      {
        id: 8,
        x: 990,
        y: 480,
        type: "output",
        bot,
        notify: true,
        save: false,
        text: "{結果}",
      },
      { id: 9, x: 330, y: 480, type: "prompt", text: "沒接上的卡" },
    ],
    edges: [
      { from: 1, to: 3 },
      { from: 2, to: 3 },
      { from: 3, to: 4 },
      { from: 4, to: 6, port: "yes" },
      { from: 4, to: 5, port: "no" },
      { from: 6, to: 7 },
      { from: 7, to: 8 },
    ],
    notes: [
      {
        id: 10,
        kind: "sticky",
        x: 330,
        y: 260,
        w: 200,
        h: 110,
        text: "週末改成 10 點？",
        color: "yellow",
        author: "你",
      },
      {
        id: 11,
        kind: "sticky",
        x: 330,
        y: 620,
        w: 200,
        h: 110,
        text: "這步是在聊天裡加的",
        color: "green",
        author: "寫作夥伴",
      },
    ],
  };
}

/** The first Bot's id (the one login makes). */
export async function firstBot(context: BrowserContext): Promise<number> {
  const all = (await (await context.request.get("/api/bots")).json()) as {
    bots: { id: number; kind: string }[];
  };
  return all.bots.find((b) => b.kind === "bot")?.id ?? 0;
}

export async function makeFlow(
  context: BrowserContext,
  name: string,
  graph?: unknown,
): Promise<number> {
  const r = await context.request.post("/api/flows", { data: { name, graph } });
  if (!r.ok())
    throw new Error(`make flow failed: ${r.status()} ${await r.text()}`);
  return ((await r.json()) as { id: number }).id;
}

/** Delete every workflow (the e2e specs share one server). */
export async function clearFlows(context: BrowserContext) {
  const all = (await (await context.request.get("/api/flows")).json()) as {
    flows?: { id: number }[];
  };
  for (const f of all.flows ?? [])
    await context.request.delete(`/api/flows/${f.id}`);
}

/** 200 cards in a chain and 100 sticky notes, for the speed check (NFR-wf-1). */
export function bigGraph() {
  const nodes: unknown[] = [{ id: 1, x: 0, y: 0, type: "trigger" }];
  const edges: unknown[] = [];
  for (let i = 2; i <= 200; i++) {
    nodes.push({
      id: i,
      x: ((i - 1) % 20) * 300,
      y: Math.floor((i - 1) / 20) * 160,
      type: "prompt",
      text: `第 ${i} 張`,
    });
    edges.push({ from: i - 1, to: i });
  }
  const notes = Array.from({ length: 100 }, (_, k) => ({
    id: 201 + k,
    kind: "sticky",
    x: (k % 10) * 600,
    y: 1700 + Math.floor(k / 10) * 160,
    w: 200,
    h: 110,
    text: `便利貼 ${k}`,
    color: "yellow",
    author: "你",
  }));
  return { nodes, edges, notes };
}

type Saved = {
  graph: {
    nodes: { id: number; x: number }[];
    edges: unknown[];
    notes: { text: string }[];
  };
};

/** The workflow as the server has it now. */
export async function savedFlow(
  context: BrowserContext,
  id: number,
): Promise<Saved> {
  return (await (
    await context.request.get(`/api/flows/${id}`)
  ).json()) as Saved;
}
