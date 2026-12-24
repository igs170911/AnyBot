/**
 * The ECharts option for a ```chart block (JSON) or a mermaid pie / xychart,
 * cleaned of anything that could run HTML or load outside files.
 */
import { dressSeries, saysItsNames, topRoom } from "./chartDress";
import { mermaidHead } from "./kind";

export type Option = Record<string, unknown>;

/** Where a chart block went wrong, shown under its source. */
export class ChartError extends Error {}

const DROP = new Set(["link", "sublink", "extraCssText", "graphic"]);

function escapeHtml(s: string): string {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/&lt;br\s*\/?&gt;/gi, "<br/>");
}

/** A copy without links, raw HTML in formatters, or `image://` pictures. */
export function sanitize(value: unknown, key = ""): unknown {
  if (typeof value === "string") {
    if (/^image:\/\//i.test(value.trim())) return undefined;
    return key === "formatter" ? escapeHtml(value) : value;
  }
  if (Array.isArray(value)) return value.map((v) => sanitize(v, key));
  if (value && typeof value === "object") {
    const out: Option = {};
    for (const [k, v] of Object.entries(value)) {
      if (DROP.has(k)) continue;
      const clean = sanitize(v, k);
      if (clean !== undefined) out[k] = clean;
    }
    return out;
  }
  return value;
}

/** JSON, or the loose JavaScript-object style models sometimes write. */
export function parseLoose(code: string): unknown {
  try {
    return JSON.parse(code);
  } catch (strict) {
    const relaxed = code
      .replace(/^\s*\/\/.*$/gm, "")
      .replace(/'((?:[^'\\\n]|\\.)*)'/g, (_, s: string) =>
        JSON.stringify(s.replace(/\\'/g, "'")),
      )
      .replace(/([{,]\s*)([A-Za-z_$][\w$]*)\s*:/g, '$1"$2":')
      .replace(/,(\s*[}\]])/g, "$1");
    try {
      return JSON.parse(relaxed);
    } catch {
      throw new ChartError((strict as Error).message);
    }
  }
}

function unquote(s: string): string {
  const t = s.trim();
  return /^"(.*)"$/.exec(t)?.[1] ?? t;
}

function body(code: string): string[] {
  const lines = code.split("\n").map((l) => l.trim());
  const head = mermaidHead(code);
  const at = lines.indexOf(head);
  return [head, ...lines.slice(at + 1)].filter(
    (l) => l && !l.startsWith("%%") && !/^acc(Title|Descr)\b/.test(l),
  );
}

/** A mermaid `pie` as a doughnut chart. */
export function pieOption(code: string): Option {
  const [head = "", ...rest] = body(code);
  let title = /\btitle\s+(.+)$/.exec(head)?.[1] ?? "";
  const data: { name: string; value: number }[] = [];
  for (const line of rest) {
    const t = /^title\s+(.+)$/.exec(line);
    if (t) {
      title = t[1] ?? "";
      continue;
    }
    const m = /^"([^"]*)"\s*:\s*(-?[\d.]+)\s*$/.exec(line);
    if (!m) throw new ChartError(line);
    data.push({ name: m[1] ?? "", value: Number(m[2]) });
  }
  if (!data.length) throw new ChartError(head);
  return {
    title: title ? { text: title } : undefined,
    series: [{ type: "pie", data }],
  };
}

function list(s: string): string[] {
  return s
    .split(",")
    .map(unquote)
    .filter((v) => v !== "");
}

type Axis = { name?: string; data?: string[]; min?: number; max?: number };

function readAxis(rest: string): Axis {
  const m =
    /^("[^"]*"|[^\s["]+)?\s*(?:\[(.*)\]|(-?[\d.]+)\s*-->\s*(-?[\d.]+))?$/.exec(
      rest.trim(),
    );
  if (!m) throw new ChartError(rest);
  const axis: Axis = {};
  if (m[1]) axis.name = unquote(m[1]);
  if (m[2] !== undefined) axis.data = list(m[2]);
  if (m[3] !== undefined) {
    axis.min = Number(m[3]);
    axis.max = Number(m[4]);
  }
  return axis;
}

function spread(axis: Axis, n: number): string[] {
  if (axis.data) return axis.data;
  const lo = axis.min ?? 1;
  const hi = axis.max ?? n;
  const step = n > 1 ? (hi - lo) / (n - 1) : 0;
  return Array.from({ length: n }, (_, i) =>
    String(+(lo + step * i).toFixed(2)),
  );
}

/** A mermaid `xychart-beta` (bars and lines over one category axis). */
export function xyOption(code: string): Option {
  const [head = "", ...rest] = body(code);
  let title = "";
  let x: Axis = {};
  let y: Axis = {};
  const series: Option[] = [];
  for (const line of rest) {
    const m = /^(title|x-axis|y-axis|bar|line)\b\s*(.*)$/.exec(line);
    if (!m) throw new ChartError(line);
    const [, word, arg = ""] = m;
    if (word === "title") title = unquote(arg);
    else if (word === "x-axis") x = readAxis(arg);
    else if (word === "y-axis") y = readAxis(arg);
    else {
      const s = /^("[^"]*")?\s*\[(.*)\]$/.exec(arg);
      if (!s) throw new ChartError(line);
      const data = list(s[2] ?? "").map(Number);
      if (data.some(Number.isNaN)) throw new ChartError(line);
      series.push({ type: word, name: s[1] ? unquote(s[1]) : undefined, data });
    }
  }
  if (!series.length) throw new ChartError(head);
  const n = Math.max(...series.map((s) => (s.data as number[]).length));
  const category = { type: "category", name: x.name, data: spread(x, n) };
  const value = { type: "value", name: y.name, min: y.min, max: y.max };
  const flip = /\bhorizontal\b/.test(head);
  return {
    title: title ? { text: title } : undefined,
    xAxis: flip ? value : category,
    yAxis: flip ? category : value,
    series,
  };
}

function seriesOf(option: Option): Option[] {
  const s = option.series;
  if (Array.isArray(s)) return s as Option[];
  return s && typeof s === "object" ? [s as Option] : [];
}

function longest(series: Option[]): number {
  return Math.max(
    0,
    ...series.map((s) => (Array.isArray(s.data) ? s.data.length : 0)),
  );
}

/** Points on one axis before a zoom bar is added. */
export const ZOOM_AFTER = 31;

/** Whether one radar holds more than one shape: each needs its name. */
function several(series: Option[]): boolean {
  return series.some((s) => s.type === "radar" && longest([s]) > 1);
}

/** Hover numbers, a legend when there is more than one thing, and zoom for long series. */
export function finishOption(option: Option): Option {
  const series = seriesOf(option);
  if (!series.length) throw new ChartError("series");
  const cartesian = "xAxis" in option || "yAxis" in option;
  const out: Option = { ...option, series: dressSeries(option, series) };
  out.tooltip ??= { trigger: cartesian ? "axis" : "item", confine: true };
  const pie = series.some((s) => s.type === "pie" || s.type === "funnel");
  if (!("legend" in option) && (series.length > 1 || pie || several(series)))
    out.legend = saysItsNames(series)
      ? undefined
      : { type: "scroll", bottom: 0 };
  if (cartesian && !("dataZoom" in option) && longest(series) > ZOOM_AFTER)
    out.dataZoom = [
      { type: "inside", zoomOnMouseWheel: "ctrl", moveOnMouseWheel: false },
      { type: "slider", height: 16, bottom: out.legend ? 28 : 8 },
    ];
  if (cartesian && !("grid" in option))
    out.grid = {
      left: 8,
      right: 16,
      top: topRoom(option),
      bottom: (out.legend ? 32 : 8) + (out.dataZoom ? 28 : 0),
      containLabel: true,
    };
  return out;
}

/** The finished, cleaned option for a block, or a ChartError. */
export function chartOption(lang: string | undefined, code: string): Option {
  let raw: unknown;
  if (lang === "mermaid") {
    raw = /^pie\b/.test(mermaidHead(code)) ? pieOption(code) : xyOption(code);
  } else raw = parseLoose(code);
  if (!raw || typeof raw !== "object" || Array.isArray(raw))
    throw new ChartError("option");
  return finishOption(sanitize(raw) as Option);
}
