import fc from "fast-check";
import { describe, expect, it } from "vitest";
import type { FlowNode } from "../../lib/api/flows";
import { fieldsOf, ruleOf } from "../../lib/scheduleRule";
import { NOW, sched } from "./fixtures.testutil";
import {
  applyFormToGraph,
  dateAtHour,
  formAtSlot,
  formFromSchedule,
  graphOf,
  isMultiStepSchedule,
  nameOf,
  newForm,
} from "./formRule";

describe("the 「＋ 排程」 form", () => {
  // FR-sch-18, FR-sch-2
  it("starts weekly on today at 09:00 and makes each rule", () => {
    const f = newForm(NOW, "2", "查競品價格");
    expect(ruleOf(f)).toEqual({ freq: "weeks", days: ["tu"], time: "09:00" });
    expect(ruleOf({ ...f, basic: "once" })).toEqual({
      freq: "once",
      date: "2026-12-15",
      time: "09:00",
    });
    expect(ruleOf({ ...f, basic: "days" })).toEqual({
      freq: "days",
      time: "09:00",
    });
    expect(ruleOf({ ...f, basic: "months" })).toEqual({
      freq: "months",
      day: 15,
      time: "09:00",
    });
    expect(ruleOf({ ...f, adv: "minutes", every: 30 })).toEqual({
      freq: "minutes",
      every: 30,
    });
    expect(ruleOf({ ...f, adv: "workdays" }).days).toEqual([
      "mo",
      "tu",
      "we",
      "th",
      "fr",
    ]);
    expect(ruleOf({ ...f, adv: "years" })).toEqual({
      freq: "years",
      month: 12,
      day: 15,
      time: "09:00",
    });
    expect(ruleOf({ ...f, adv: "weeks", every: 2 })).toEqual({
      freq: "weeks",
      every: 2,
      days: ["tu"],
      time: "09:00",
    });
  });

  it("shows the inputs a rule needs", () => {
    const f = newForm(NOW);
    expect(fieldsOf(f)).toMatchObject({
      days: true,
      time: true,
      every: false,
      date: false,
    });
    expect(fieldsOf({ ...f, basic: "once" }).date).toBe(true);
    expect(fieldsOf({ ...f, adv: "minutes" })).toMatchObject({
      time: false,
      every: true,
      days: false,
    });
    expect(fieldsOf({ ...f, adv: "years" })).toMatchObject({
      month: true,
      monthDay: true,
      every: false,
    });
  });

  // FR-sch-1
  it("is a two-card workflow named after its first line", () => {
    const f = newForm(
      NOW,
      "2",
      "  查這週競品的價格變化，寫成一頁並附上來源連結\n第二行",
    );
    expect(nameOf(f.task)).toBe("查這週競品的價格變化，寫成一頁並附上來源");
    const g = graphOf(f);
    expect(g.nodes.map((n) => n.type)).toEqual(["trigger", "bot"]);
    expect(g.nodes[0]).toMatchObject({ on: "schedule" });
    expect(g.nodes[1]).toMatchObject({ bot: 2, files: false });
    expect(g.edges).toEqual([{ from: 1, to: 2 }]);
  });

  it("pre-fills a slot, converts a schedule back, and preserves extra workflow nodes on edit", () => {
    const slot = dateAtHour(new Date(2026, 11, 17).getTime(), 13);
    const sf = formAtSlot(slot);
    expect(sf.time).toBe("13:00");
    expect(sf.date).toBe("2026-12-17");
    expect(sf.days).toEqual(["th"]);

    const fromSched = formFromSchedule(
      sched({ bot: 2, task: "每日摘要" }),
      NOW,
    );
    expect(fromSched.bot).toBe("2");
    expect(fromSched.task).toBe("每日摘要");
    expect(fromSched.time).toBe("07:30");

    const multi = {
      nodes: [
        ...graphOf(newForm(NOW, "2", "舊任務")).nodes,
        {
          id: 3,
          x: 640,
          y: 0,
          type: "output" as const,
          bot: 2,
          notify: true,
          save: false,
          text: "",
        },
      ],
      edges: [
        { from: 1, to: 2 },
        { from: 2, to: 3 },
      ],
      notes: [],
    };
    expect(isMultiStepSchedule(graphOf(newForm(NOW, "2", "單步")))).toBe(false);
    expect(isMultiStepSchedule(multi)).toBe(true);
    const edited = applyFormToGraph(multi, newForm(NOW, "3", "更新後的任務"));
    expect(edited.nodes).toHaveLength(3);
    expect(edited.edges).toHaveLength(2);
    expect(edited.nodes[1]).toMatchObject({ bot: 3, task: "更新後的任務" });
    expect(edited.nodes[2]).toMatchObject({ id: 3, type: "output" });
  });

  // an edit changes the trigger and the first Bot card, whatever else is on the canvas
  it("never adds, drops or renumbers a card of an edited workflow", () => {
    const kinds = fc.constantFrom("bot", "model", "prompt", "output", "check");
    fc.assert(
      fc.property(fc.array(kinds, { maxLength: 6 }), (list) => {
        const nodes = ["trigger", ...list].map((type, i) => ({
          id: i + 1,
          x: i,
          y: 0,
          type,
        })) as FlowNode[];
        const g = { nodes, edges: [], notes: [] };
        const got = applyFormToGraph(g, newForm(NOW, "3", "新任務"));
        expect(got.nodes.map((n) => [n.id, n.type])).toEqual(
          nodes.map((n) => [n.id, n.type]),
        );
        const at = list.indexOf("bot") + 1;
        got.nodes.forEach((n, i) => {
          if (i > 0 && i !== at) expect(n).toEqual(nodes[i]);
        });
      }),
    );
  });
});
