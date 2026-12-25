import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import fc from "fast-check";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { stubBrowser } from "../browser.testutil";
import { Markdown } from "./Markdown";
import { chartOf, shareOf, sharesOf } from "./tableData";

vi.mock("./diagram/Diagram", () => ({
  Diagram: ({ code }: { code: string }) => (
    <pre data-testid="chart">{code}</pre>
  ),
}));

beforeEach(() => stubBrowser());
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const md = (text: string) => render(<Markdown text={text} />).container;

/** What the page draws by itself from ordinary Markdown (FR-chat-23). */
describe("a list of names and words", () => {
  it("becomes_cards_with_the_name_on_its_own_line", () => {
    const el = md(
      "- **快**：三天就到\n- **省:** 不用[運費](https://a.b)\n- **穩** - 有保固",
    );
    const items = [...el.querySelectorAll("ul.md-points > li")];
    expect(items.map((li) => li.querySelector("strong")?.textContent)).toEqual([
      "快",
      "省",
      "穩",
    ]);
    expect(items.map((li) => li.querySelector("span")?.textContent)).toEqual([
      "三天就到",
      " 不用運費a.b",
      "有保固",
    ]);
    expect(el.querySelector("a")?.getAttribute("href")).toBe("https://a.b");
  });

  it("keeps_its_numbers_and_stands_in_one_column_when_long", () => {
    const el = md(`1. **一**：短\n\n2. **二**：${"長".repeat(120)}`);
    expect(el.querySelector("ol.md-points.long")).not.toBeNull();
  });

  it.each([
    ["one_item", "- **a**：b"],
    ["a_plain_item_among_them", "- **a**：b\n- c"],
    ["bold_words_that_are_not_a_name", "- **a** 很好\n- **b** 也是"],
    ["a_list_inside", "- **a**：b\n  - c\n- **d**：e"],
    ["a_checklist", "- [ ] **a**：b\n- [ ] **c**：d"],
    ["a_name_with_no_words", "- **a**：\n- **b**："],
  ])("stays_a_list_with_%s", (_, text) => {
    expect(md(text).querySelector(".md-points")).toBeNull();
  });

  it("loses_no_word_whatever_is_in_it", () => {
    const word = fc
      .stringMatching(/^[a-z0-9 ，。]{1,20}$/)
      .filter((s) => s.trim() !== "");
    fc.assert(
      fc.property(
        fc.array(fc.tuple(word, word), { minLength: 2, maxLength: 5 }),
        (all) => {
          const el = md(
            all.map(([a, b]) => `- **${a.trim()}**：${b.trim()}`).join("\n"),
          );
          const said = (el.textContent ?? "").replace(/[\s：]/g, "");
          expect(said).toBe(all.flat().join("").replace(/\s/g, ""));
          cleanup();
        },
      ),
      { numRuns: 40 },
    );
  });
});

describe("the numbers of a table", () => {
  it("a_share_is_a_percent_or_a_mark", () => {
    expect(["85%", "4/5", "7.5 / 10", "100/100"].map(shareOf)).toEqual([
      0.85, 0.8, 0.75, 1,
    ]);
    for (const no of ["120%", "3/14", "12/31", "6/5", "85", "", "-5%", "★★★★☆"])
      expect(shareOf(no), no).toBeNull();
    expect(sharesOf(["85%", "—"])).toBeNull();
  });

  it("shares_get_a_bar_and_sorting_moves_it_along", () => {
    const el = md("| 店 | 評分 |\n|---|---|\n| a | 4/5 |\n| b | 2/5 |");
    const bars = () =>
      [...el.querySelectorAll<HTMLElement>("td[data-share]")].map((c) =>
        c.style.getPropertyValue("--share"),
      );
    expect(bars()).toEqual(["0.8", "0.4"]);
    fireEvent.click(screen.getByRole("button", { name: "評分" }));
    expect(bars()).toEqual(["0.4", "0.8"]);
  });

  it("one_press_draws_it_and_another_puts_it_away", () => {
    md(
      "| 月份 | 收入 | 支出 | 備註 |\n|---|---|---|---|\n| 1月 | $1,200 | $300 | 好 |\n| 2月 | $1,500 | $200 | - |\n| 3月 | $900 | $100 | - |",
    );
    fireEvent.click(screen.getByRole("button", { name: "圖表" }));
    const option = JSON.parse(screen.getByTestId("chart").textContent ?? "");
    expect(option.xAxis.data).toEqual(["1月", "2月", "3月"]);
    expect(option.series).toEqual([
      { name: "收入", type: "line", data: [1200, 1500, 900] },
      { name: "支出", type: "line", data: [300, 200, 100] },
    ]);
    fireEvent.click(screen.getByRole("button", { name: "圖表" }));
    expect(screen.queryByTestId("chart")).toBeNull();
  });

  it("draws_only_what_can_be_compared", () => {
    const rows = [
      ["a", "10 kg", "$5"],
      ["b", "20 kg", "$7"],
    ];
    const option = JSON.parse(chartOf(["n", "w", "p"], rows) ?? "");
    // kilograms and dollars do not share an axis
    expect(option.series).toEqual([{ name: "w", type: "bar", data: [10, 20] }]);
    expect(
      chartOf(
        ["n", "w"],
        [
          ["a", "x"],
          ["b", "y"],
        ],
      ),
    ).toBeNull();
    expect(chartOf(["n", "w"], [["a", "1"]])).toBeNull();
  });
});
