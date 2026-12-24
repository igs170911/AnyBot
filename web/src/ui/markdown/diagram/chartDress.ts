/** How a chart looks when the Bot only wrote its numbers; whatever the Bot set itself stays. */
import type { Option } from "./chartOption";

/** Room at the top of the plot for the name of an axis, or for a title and its second line. */
export function topRoom(option: Option): number {
  const t = option.title;
  if (isObject(t) && t.text) return t.subtext ? 72 : 48;
  const axes = [option.xAxis, option.yAxis].flat();
  return axes.some((a) => isObject(a) && a.name) ? 36 : 24;
}

/** Most slices that carry their own words; more than this go to a legend. */
export const SLICE_WORDS = 8;

const isObject = (v: unknown): v is Option =>
  Boolean(v) && typeof v === "object" && !Array.isArray(v);

/** `base` with what `own` says on top, one level down. */
function under(base: Option, own: unknown): Option {
  return isObject(own) ? { ...base, ...own } : base;
}

function amount(d: unknown): number {
  const v = isObject(d) ? d.value : d;
  return Number(Array.isArray(v) ? v[v.length - 1] : v);
}

const points = (s: Option): unknown[] => (Array.isArray(s.data) ? s.data : []);

function bar(s: Option, flat: boolean): Option {
  const round = s.stack || points(s).some((d) => amount(d) < 0);
  const ends = flat ? [0, 4, 4, 0] : [4, 4, 0, 0];
  return {
    barMaxWidth: 36,
    ...s,
    itemStyle: under({ borderRadius: round ? 2 : ends }, s.itemStyle),
  };
}

function line(s: Option, alone: boolean): Option {
  return {
    showSymbol: points(s).length <= 12,
    ...(alone ? { areaStyle: { opacity: 0.12 } } : {}),
    ...s,
  };
}

function pie(s: Option, alone: boolean): Option {
  const worded = alone && points(s).length <= SLICE_WORDS;
  return {
    percentPrecision: 1,
    ...(alone ? { radius: ["44%", "68%"] } : {}),
    ...s,
    label: under(
      worded ? { formatter: "{b}\n{d}%" } : { show: false },
      s.label,
    ),
  };
}

function gauge(s: Option): Option {
  return {
    progress: { show: true, width: 12, roundCap: true },
    axisLine: { roundCap: true, lineStyle: { width: 12 } },
    pointer: { show: false },
    axisTick: { show: false },
    splitLine: { show: false },
    axisLabel: { show: false },
    ...s,
    detail: under({ offsetCenter: [0, 0] }, s.detail),
    title: under({ offsetCenter: [0, "32%"] }, s.title),
  };
}

/** One series with the looks its kind gets. */
export function dressSeries(option: Option, all: Option[]): Option[] {
  const alone = all.length === 1;
  const y = Array.isArray(option.yAxis) ? option.yAxis[0] : option.yAxis;
  const flat = isObject(y) && y.type === "category";
  return all.map((s) => {
    if (s.type === "bar") return bar(s, flat);
    if (s.type === "line") return line(s, alone);
    if (s.type === "pie") return pie(s, alone);
    if (s.type === "gauge") return gauge(s);
    return s;
  });
}

/** Whether the slices say their own names, so a legend would repeat them. */
export function saysItsNames(all: Option[]): boolean {
  const only = all.length === 1 ? all[0] : undefined;
  return only?.type === "pie" && points(only).length <= SLICE_WORDS;
}

/** The chart's title for the card's bar, and the chart without it. */
export function liftTitle(option: Option): { label?: string; option: Option } {
  const t = option.title;
  if (!isObject(t) || typeof t.text !== "string" || !t.text.trim())
    return { option };
  const { title: _, ...rest } = option;
  const more = typeof t.subtext === "string" ? t.subtext : "";
  const label = [t.text, more]
    .map((x) => x.trim())
    .filter(Boolean)
    .join(" · ");
  const grid = option.grid;
  const top = topRoom(option);
  if (isObject(grid) && grid.top === top)
    return {
      label,
      option: { ...rest, grid: { ...grid, top: topRoom(rest) } },
    };
  return { label, option: rest };
}
