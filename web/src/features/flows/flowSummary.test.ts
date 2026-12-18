import { describe, expect, it } from "vitest";
import type { Flow } from "../../lib/api/flows";
import { bot } from "../../lib/fixtures.testutil";
import {
  applyClientFilter,
  botIdsOf,
  groupFlowsByBot,
  pageNumbers,
  stepCountOf,
  triggerOf,
} from "./flowSummary";

const makeFlow = (
  id: number,
  name: string,
  botId: number | null,
  on: "manual" | "schedule" | "webhook" = "manual",
): Flow => ({
  id,
  name,
  created_ms: id,
  updated_ms: id,
  graph: {
    nodes: [
      { id: 1, x: 0, y: 0, type: "trigger", on },
      botId === null
        ? { id: 2, x: 300, y: 0, type: "prompt", text: "plain" }
        : {
            id: 2,
            x: 300,
            y: 0,
            type: "bot",
            bot: botId,
            task: "t",
            files: false,
          },
    ],
    edges: [{ from: 1, to: 2 }],
    notes: [],
  },
});

describe("flowSummary helpers", () => {
  it("extracts bot ids, step count, and trigger kind from graph or server fields", () => {
    const f = makeFlow(1, "晨報", 2, "schedule");
    expect(botIdsOf(f)).toEqual([2]);
    expect(stepCountOf(f)).toBe(1);
    expect(triggerOf(f)).toBe("schedule");

    const plain = makeFlow(2, "純提示", null, "webhook");
    expect(botIdsOf(plain)).toEqual([]);
    expect(triggerOf(plain)).toBe("webhook");
  });

  it("groups workflows by Bot in Bot order with unassigned last", () => {
    const bots = [bot(2, { name: "研究助理" }), bot(5, { name: "寫作夥伴" })];
    const groups = groupFlowsByBot(
      [
        makeFlow(1, "無Bot", null),
        makeFlow(2, "寫作1", 5),
        makeFlow(3, "研究1", 2),
        makeFlow(4, "研究2", 2),
      ],
      bots,
    );
    expect(groups.map((g) => g.key)).toEqual(["2", "5", "none"]);
    expect(groups[0].flows.map((f) => f.id)).toEqual([3, 4]);
  });

  it("filters by bot, trigger, search query and paginates deterministically", () => {
    const all = [
      makeFlow(1, "Alpha Morning", 2, "schedule"),
      makeFlow(2, "Alpha Manual", 2, "manual"),
      makeFlow(3, "Beta Hook", 5, "webhook"),
      makeFlow(4, "Plain Prompt", null, "manual"),
    ];
    const p1 = applyClientFilter(all, { page: 1, page_size: 2 });
    expect(p1.total).toBe(4);
    expect(p1.flows.map((f) => f.id)).toEqual([1, 2]);
    expect(p1.bot_counts).toEqual({ "2": 2, "5": 1 });
    expect(p1.unassigned_count).toBe(1);

    const byBot = applyClientFilter(all, { bot_id: "2", trigger: "schedule" });
    expect(byBot.flows.map((f) => f.id)).toEqual([1]);

    const none = applyClientFilter(all, { bot_id: "none" });
    expect(none.flows.map((f) => f.id)).toEqual([4]);

    const byQ = applyClientFilter(all, { q: "alpha" });
    expect(byQ.total).toBe(2);
  });

  it("builds compact page number lists with ellipsis gaps", () => {
    expect(pageNumbers(1, 4)).toEqual([1, 2, 3, 4]);
    expect(pageNumbers(5, 12)).toEqual([1, "gap", 4, 5, 6, "gap", 12]);
    expect(pageNumbers(1, 10)).toEqual([1, 2, "gap", 10]);
  });
});
