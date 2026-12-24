/** Design-token colours for the diagram libraries, which need real colour values. */
import { useEffect, useState } from "react";

export function cssVar(name: string): string {
  return getComputedStyle(document.documentElement)
    .getPropertyValue(name)
    .trim();
}

const readTheme = () => document.documentElement.dataset.theme ?? "";

/** The current theme name; changes when the page switches light/dark. */
export function useThemeName(): string {
  const [name, setName] = useState(readTheme);
  useEffect(() => {
    const obs = new MutationObserver(() => setName(readTheme()));
    obs.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    return () => obs.disconnect();
  }, []);
  return name;
}

const SERIES = ["--acc", "--blue", "--ok", "--amber", "--syn-type", "--bad"];

const palettes = new Map<string, string[]>();

/** Series and branch colours for a theme, in order (read once per theme). */
export function palette(theme: string): string[] {
  let colors = palettes.get(theme);
  if (!colors?.every(Boolean)) {
    colors = SERIES.map(cssVar);
    palettes.set(theme, colors);
  }
  return colors;
}

/** `#rrggbb` (or `#rgb`) with an alpha; other colour strings come back as they are. */
export function alpha(color: string, a: number): string {
  let hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(color)?.[1];
  if (!hex) return color;
  if (hex.length === 3) hex = [...hex].map((c) => c + c).join("");
  const n = Number.parseInt(hex, 16);
  return `rgba(${n >> 16}, ${(n >> 8) & 255}, ${n & 255}, ${a})`;
}

function axis(ink: string, sub: string, line: string, split: boolean) {
  return {
    axisLine: { lineStyle: { color: line } },
    axisTick: { lineStyle: { color: line } },
    axisLabel: { color: sub, hideOverlap: true },
    splitLine: { show: split, lineStyle: { color: line } },
    nameTextStyle: { color: sub },
    axisPointer: { lineStyle: { color: sub }, label: { color: ink } },
  };
}

/** An ECharts theme object for the light/dark tokens of `theme`. */
export function echartsTheme(theme: string): Record<string, unknown> {
  const [ink, sub, line, card, raise, acc] = [
    "--ink",
    "--sub",
    "--line",
    "--card",
    "--raise",
    "--acc",
  ].map(cssVar) as [string, string, string, string, string, string];
  const fontFamily = cssVar("--font-ui") || "sans-serif";
  return {
    darkMode: theme === "dark",
    // past the last colour, the same ones again but lighter: many slices stay apart
    color: [...palette(theme), ...palette(theme).map((c) => alpha(c, 0.5))],
    backgroundColor: "transparent",
    textStyle: { color: ink, fontFamily },
    title: {
      left: "center",
      textStyle: {
        color: ink,
        fontSize: Number.parseFloat(cssVar("--fs-body")) || 14,
        fontWeight: 600,
      },
      subtextStyle: { color: sub },
    },
    legend: {
      icon: "roundRect",
      itemWidth: 10,
      itemHeight: 10,
      itemGap: 16,
      textStyle: { color: sub },
      inactiveColor: line,
      pageTextStyle: { color: sub },
      pageIconColor: sub,
      pageIconInactiveColor: line,
    },
    tooltip: {
      backgroundColor: card,
      borderColor: line,
      borderWidth: 1,
      textStyle: { color: ink, fontFamily },
      extraCssText: `border-radius: ${cssVar("--r1")}; box-shadow: ${cssVar("--pop-shadow")};`,
    },
    categoryAxis: axis(ink, sub, line, false),
    valueAxis: {
      ...axis(ink, sub, line, true),
      axisLine: { show: false },
      axisTick: { show: false },
    },
    logAxis: axis(ink, sub, line, true),
    timeAxis: axis(ink, sub, line, false),
    radar: {
      axisName: { color: ink },
      axisLine: { lineStyle: { color: line } },
      splitLine: { lineStyle: { color: line } },
      splitArea: { show: false },
      radius: "62%",
    },
    gauge: {
      axisLine: { lineStyle: { color: [[1, line]] } },
      axisLabel: { color: sub },
      axisTick: { lineStyle: { color: sub } },
      splitLine: { lineStyle: { color: sub } },
      title: { color: sub },
      detail: { color: ink },
    },
    dataZoom: {
      borderColor: line,
      backgroundColor: "transparent",
      fillerColor: alpha(acc, 0.14),
      handleStyle: { color: card, borderColor: sub },
      moveHandleStyle: { color: raise },
      textStyle: { color: sub },
      dataBackground: {
        lineStyle: { color: sub },
        areaStyle: { color: raise },
      },
    },
    line: { symbolSize: 6, lineStyle: { width: 2 } },
    pie: {
      itemStyle: { borderColor: card, borderWidth: 2 },
      label: { color: ink, textBorderWidth: 0 },
    },
  };
}
