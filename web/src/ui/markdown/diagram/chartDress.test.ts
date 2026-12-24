import { describe, expect, it } from "vitest";
import { liftTitle, SLICE_WORDS } from "./chartDress";
import { finishOption, type Option } from "./chartOption";

const first = (o: Option) => (o.series as Option[])[0] as Option;
const cat = { type: "category" };

describe("chart looks", () => {
  it("rounds_the_end_of_a_bar_the_way_it_grows", () => {
    const ends = (o: Option) =>
      (first(finishOption(o)).itemStyle as Option).borderRadius;
    const bar = { type: "bar", data: [1, 2] };
    expect(ends({ xAxis: cat, series: [bar] })).toEqual([4, 4, 0, 0]);
    expect(ends({ xAxis: {}, yAxis: cat, series: [bar] })).toEqual([
      0, 4, 4, 0,
    ]);
    expect(
      ends({ xAxis: cat, series: [{ ...bar, data: [1, { value: -2 }] }] }),
    ).toBe(2);
    expect(ends({ xAxis: cat, series: [{ ...bar, stack: "a" }] })).toBe(2);
  });

  it("keeps_what_the_bot_set_itself", () => {
    const o = finishOption({
      xAxis: cat,
      series: [
        {
          type: "bar",
          data: [1],
          barMaxWidth: 9,
          itemStyle: { color: "red", borderRadius: 0 },
        },
      ],
    });
    expect(first(o)).toMatchObject({
      barMaxWidth: 9,
      itemStyle: { color: "red", borderRadius: 0 },
    });
  });

  it("fills_under_a_line_only_when_it_is_the_only_one", () => {
    const l = { type: "line", data: [1, 2] };
    expect(
      first(finishOption({ xAxis: cat, series: [l] })).areaStyle,
    ).toBeTruthy();
    expect(
      first(finishOption({ xAxis: cat, series: [l, l] })).areaStyle,
    ).toBeUndefined();
  });

  it("moves_the_words_of_many_slices_to_a_legend", () => {
    const pie = (n: number) =>
      finishOption({
        series: [
          {
            type: "pie",
            data: Array.from({ length: n }, (_, i) => ({
              name: `${i}`,
              value: 1,
            })),
          },
        ],
      });
    expect(pie(SLICE_WORDS).legend).toBeUndefined();
    const many = pie(SLICE_WORDS + 1);
    expect(many.legend).toBeTruthy();
    expect(first(many).label).toEqual({ show: false });
  });

  it("lifts_a_plain_title_and_gives_its_room_back", () => {
    const o = finishOption({
      title: { text: " 每月用電 " },
      xAxis: cat,
      series: [{ type: "bar", data: [1] }],
    });
    const up = liftTitle(o);
    expect(up.label).toBe("每月用電");
    expect(up.option.title).toBeUndefined();
    expect((up.option.grid as Option).top).toBe(24);
  });

  it("puts_the_second_line_of_a_title_in_the_bar_too_and_not_on_the_plot", () => {
    const o = finishOption({
      title: { text: "營收", subtext: "單位：萬元" },
      xAxis: cat,
      yAxis: { name: "萬元" },
      series: [{ type: "bar", data: [1] }],
    });
    // drawn inside (a saved picture), both lines have room
    expect((o.grid as Option).top).toBe(72);
    const up = liftTitle(o);
    expect(up.label).toBe("營收 · 單位：萬元");
    expect((up.option.grid as Option).top).toBe(36);
  });

  it("names_the_shapes_of_a_radar_when_there_are_several", () => {
    const radar = (n: number) =>
      finishOption({
        radar: {},
        series: [
          { type: "radar", data: Array.from({ length: n }, () => ({})) },
        ],
      });
    expect(radar(2).legend).toBeTruthy();
    expect(radar(1).legend).toBeUndefined();
  });
});
