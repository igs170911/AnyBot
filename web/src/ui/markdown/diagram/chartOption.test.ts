import { describe, expect, it } from "vitest";
import {
  ChartError,
  chartOption,
  finishOption,
  parseLoose,
  pieOption,
  sanitize,
  xyOption,
} from "./chartOption";

describe("chart blocks", () => {
  it("reads_json_and_adds_tooltip_and_grid", () => {
    const o = chartOption(
      "chart",
      '{"xAxis":{"type":"category","data":["一","二"]},"yAxis":{},"series":[{"type":"bar","data":[1,2]}]}',
    );
    expect(o.tooltip).toMatchObject({ trigger: "axis" });
    expect(o.legend).toBeUndefined();
    expect(o.dataZoom).toBeUndefined();
    expect(o.grid).toMatchObject({ containLabel: true });
  });

  it("adds_a_legend_for_several_series_and_zoom_for_long_ones", () => {
    const data = Array.from({ length: 40 }, (_, i) => i);
    const o = finishOption({
      xAxis: {},
      yAxis: {},
      title: { text: "t" },
      series: [
        { type: "line", data },
        { type: "line", data },
      ],
    });
    expect(o.legend).toBeTruthy();
    expect(o.dataZoom).toHaveLength(2);
    expect(o.grid).toMatchObject({ top: 48, bottom: 60 });
  });

  it("keeps_what_the_option_already_says", () => {
    const o = finishOption({
      series: { type: "pie", data: [] },
      legend: { show: false },
      tooltip: { show: false },
    });
    expect(o.legend).toEqual({ show: false });
    expect(o.tooltip).toEqual({ show: false });
    expect(o.grid).toBeUndefined();
  });

  it("reads_the_loose_object_style", () => {
    expect(
      parseLoose("{\n// note\n title: {text: 'it\\'s'}, series: [1,2,],}"),
    ).toEqual({ title: { text: "it's" }, series: [1, 2] });
    expect(() => parseLoose("{oops")).toThrow(ChartError);
  });

  it("refuses_what_is_not_a_chart", () => {
    expect(() => chartOption("chart", "[1,2]")).toThrow(ChartError);
    expect(() => chartOption("chart", "null")).toThrow(ChartError);
    expect(() => chartOption("chart", '{"title":{}}')).toThrow("series");
  });

  it("removes_html_links_and_outside_images", () => {
    const clean = sanitize({
      title: { text: "a", link: "javascript:alert(1)", sublink: "x" },
      tooltip: {
        formatter: "{b}<br/>{c}<img src=x onerror=alert(1)>",
        extraCssText: "background:url(http://x)",
      },
      series: [{ symbol: "image://http://evil/x.png", data: [1] }],
      graphic: [{ type: "image" }],
      flag: true,
    });
    expect(clean).toEqual({
      title: { text: "a" },
      tooltip: { formatter: "{b}<br/>{c}&lt;img src=x onerror=alert(1)&gt;" },
      series: [{ data: [1] }],
      flag: true,
    });
  });
});

describe("mermaid pie", () => {
  it("becomes_a_doughnut_whose_slices_say_name_and_share", () => {
    const o = chartOption(
      "mermaid",
      'pie showData\n  title 寵物\n  "狗" : 386\n  "貓" : 85.5\n',
    );
    expect(o.title).toEqual({ text: "寵物" });
    expect(o.series).toEqual([
      {
        type: "pie",
        radius: ["44%", "68%"],
        percentPrecision: 1,
        label: { formatter: "{b}\n{d}%" },
        data: [
          { name: "狗", value: 386 },
          { name: "貓", value: 85.5 },
        ],
      },
    ]);
    expect(o.legend).toBeUndefined();
    expect(o.tooltip).toMatchObject({ trigger: "item" });
  });

  it("reads_the_title_on_the_first_line_and_refuses_bad_lines", () => {
    expect(pieOption('pie title 標題\n"a": 1').title).toEqual({
      text: "標題",
    });
    expect(() => pieOption("pie\n  a: 1")).toThrow(ChartError);
    expect(() => pieOption("pie title x")).toThrow(ChartError);
  });
});

describe("mermaid xychart", () => {
  it("becomes_bars_and_lines_over_categories", () => {
    const o = xyOption(`xychart-beta
    title "營收"
    x-axis [一月, 二月, "三 月"]
    y-axis "金額" 4000 --> 11000
    bar [5000, 6000, 7500]
    line "趨勢" [5000, 6000, 7500]`);
    expect(o.title).toEqual({ text: "營收" });
    expect(o.xAxis).toMatchObject({
      type: "category",
      data: ["一月", "二月", "三 月"],
    });
    expect(o.yAxis).toMatchObject({
      type: "value",
      name: "金額",
      min: 4000,
      max: 11000,
    });
    expect(o.series).toEqual([
      { type: "bar", name: undefined, data: [5000, 6000, 7500] },
      { type: "line", name: "趨勢", data: [5000, 6000, 7500] },
    ]);
  });

  it("spreads_a_numeric_x_range_and_flips_when_horizontal", () => {
    const o = xyOption(
      'xychart-beta horizontal\nx-axis "x" 0 --> 10\nbar [1, 2, 3]',
    );
    expect(o.yAxis).toMatchObject({ type: "category", data: ["0", "5", "10"] });
    expect(o.xAxis).toMatchObject({ type: "value" });
    expect(xyOption("xychart-beta\nline [4]").xAxis).toMatchObject({
      data: ["1"],
    });
  });

  it("refuses_what_it_cannot_read", () => {
    expect(() => xyOption("xychart-beta\nbar [a, b]")).toThrow(ChartError);
    expect(() => xyOption("xychart-beta\nbar 1, 2")).toThrow(ChartError);
    expect(() => xyOption("xychart-beta\nscatter [1]")).toThrow(ChartError);
    expect(() => xyOption("xychart-beta\nx-axis a b c\nbar [1]")).toThrow(
      ChartError,
    );
    expect(() => xyOption("xychart-beta\ntitle x")).toThrow(ChartError);
  });
});
