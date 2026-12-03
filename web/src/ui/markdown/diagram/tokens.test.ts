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
