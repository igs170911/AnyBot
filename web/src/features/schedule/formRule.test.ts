import { describe, expect, it } from "vitest";
import { fieldsOf, ruleOf } from "../../lib/scheduleRule";
import { NOW } from "./fixtures.testutil";
import { graphOf, nameOf, newForm } from "./formRule";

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
    expect(g.nodes[0]).toMatchObject({ on: "schedule", missed: "once" });
    expect(g.nodes[1]).toMatchObject({ bot: 2, files: false });
    expect(g.edges).toEqual([{ from: 1, to: 2 }]);
  });
});
