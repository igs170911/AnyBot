import { describe, expect, it } from "vitest";
import { wrapLooseWidgets } from "./wrapLooseWidgets";

describe("wrapLooseWidgets", () => {
  it("wraps consecutive loose ab-* tags into a single widget code fence", () => {
    const raw =
      "臺灣四階段審驗\n\n" +
      "<ab-steps> 1. 車安中心技術審議 </ab-steps>\n" +
      "<ab-checklist> <li>交通部目標年底前完成審查</li> </ab-checklist>\n\n" +
      "結語";
    const out = wrapLooseWidgets(raw);
    expect(out).toContain("```widget\n<ab-steps>");
    expect(out).toContain("</ab-checklist>\n```");
    expect(out.match(/```widget/g)?.length).toBe(1);
    expect(out).toContain("結語");
  });

  it("does not double-wrap tags already inside a widget fence or inline code", () => {
    const raw =
      "用 `<ab-steps>demo</ab-steps>` 範例：\n\n" +
      "```widget\n<ab-steps><li>A</li></ab-steps>\n```";
    expect(wrapLooseWidgets(raw)).toBe(raw);
  });

  it("leaves plain markdown untouched", () => {
    const raw = "# 標題\n\n一般文字與 **粗體**。";
    expect(wrapLooseWidgets(raw)).toBe(raw);
  });
});
