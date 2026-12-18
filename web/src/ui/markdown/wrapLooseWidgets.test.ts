import fc from "fast-check";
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

  it("wraps nested same-name ab-* tags without splitting on the inner closing tag", () => {
    const raw =
      "重點總覽\n\n" +
      '<ab-card title="外層"><ab-card title="內層">細節</ab-card></ab-card>\n\n' +
      "延伸說明";
    const out = wrapLooseWidgets(raw);
    expect(out).toBe(
      "重點總覽\n\n" +
        '```widget\n<ab-card title="外層"><ab-card title="內層">細節</ab-card></ab-card>\n```\n\n' +
        "延伸說明",
    );
  });

  it("wraps self-closing loose ab-* tags", () => {
    const raw =
      '今日指標\n\n<ab-stat label="營收" value="120萬" delta="+12%" />\n\n說明';
    const out = wrapLooseWidgets(raw);
    expect(out).toBe(
      '今日指標\n\n```widget\n<ab-stat label="營收" value="120萬" delta="+12%" />\n```\n\n說明',
    );
  });

  it("preserves arbitrary nested same-name ab-* runs inside one widget fence", () => {
    const tagArb = fc.constantFrom("card", "grid", "tabs", "collapse");
    fc.assert(
      fc.property(tagArb, fc.integer({ min: 1, max: 4 }), (tag, depth) => {
        const open = `<ab-${tag} title="L">`.repeat(depth);
        const close = `</ab-${tag}>`.repeat(depth);
        const widget = `${open}內容${close}`;
        const out = wrapLooseWidgets(`前言\n\n${widget}\n\n後記`);
        expect(out).toBe(`前言\n\n\`\`\`widget\n${widget}\n\`\`\`\n\n後記`);
      }),
    );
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
