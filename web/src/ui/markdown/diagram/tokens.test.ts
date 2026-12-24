import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { alpha, echartsTheme, palette, useThemeName } from "./tokens";

afterEach(() => {
  document.documentElement.removeAttribute("style");
  delete document.documentElement.dataset.theme;
});

describe("tokens", () => {
  it("builds_series_colours_and_the_chart_theme_from_css_variables", () => {
    const root = document.documentElement.style;
    root.setProperty("--acc", "#c06244");
    root.setProperty("--ink", "#25221f");
    root.setProperty("--card", "#ffffff");
    expect(palette("t1")[0]).toBe("#c06244");
    expect(palette("t1")).toHaveLength(6);
    const theme = echartsTheme("dark") as {
      darkMode: boolean;
      color: string[];
      textStyle: { color: string };
      tooltip: { backgroundColor: string };
      dataZoom: { fillerColor: string };
    };
    expect(theme.darkMode).toBe(true);
    expect(theme.color[0]).toBe("#c06244");
    expect(theme.textStyle.color).toBe("#25221f");
    expect(theme.tooltip.backgroundColor).toBe("#ffffff");
    expect(theme.dataZoom.fillerColor).toBe("rgba(192, 98, 68, 0.14)");
  });

  it("writes_radar_and_gauge_words_in_the_theme_ink_and_repeats_no_colour_early", () => {
    const root = document.documentElement.style;
    root.setProperty("--ink", "#eeeeee");
    root.setProperty("--acc", "#c06244");
    const t = echartsTheme("dark") as {
      color: string[];
      radar: { axisName: { color: string } };
      gauge: { detail: { color: string } };
      valueAxis: { axisLabel: { hideOverlap: boolean } };
    };
    expect(t.radar.axisName.color).toBe("#eeeeee");
    expect(t.gauge.detail.color).toBe("#eeeeee");
    expect(t.valueAxis.axisLabel.hideOverlap).toBe(true);
    expect(t.color).toHaveLength(12);
    expect(t.color[6]).not.toBe(t.color[0]);
  });

  it("adds_alpha_to_hex_colours_only", () => {
    expect(alpha("#fff", 0.5)).toBe("rgba(255, 255, 255, 0.5)");
    expect(alpha("red", 0.5)).toBe("red");
  });

  it("follows_the_theme_attribute", async () => {
    document.documentElement.dataset.theme = "light";
    const { result } = renderHook(() => useThemeName());
    expect(result.current).toBe("light");
    await act(async () => {
      document.documentElement.dataset.theme = "dark";
      await Promise.resolve();
    });
    expect(result.current).toBe("dark");
  });
});
