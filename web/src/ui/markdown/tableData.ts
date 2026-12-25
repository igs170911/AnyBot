/** A sign, a currency, the digits, and a short unit such as `%`, `年` or `kg`. */
const NUMBER =
  /^([-+−]?)((?:NT|US|HK)?[$¥€])?(\d[\d,]*(?:\.\d+)?)\s?(%|[^\d\s.,:/~–-]{1,4})?$/;

/** The number in a cell such as `$1,200`, `98%`, `1.8 年` or `−3`; null when it is not one. */
export function numberOf(text: string): number | null {
  const m = NUMBER.exec(text.trim());
  if (!m) return null;
  const n = Number((m[3] ?? "").replace(/,/g, ""));
  if (Number.isNaN(n)) return null;
  return m[1] === "-" || m[1] === "−" ? -n : n;
}

/** What the number counts: cells are only comparable when this is the same. */
function unitOf(text: string): string {
  const m = NUMBER.exec(text.trim());
  return `${m?.[2] ?? ""}|${m?.[4] ?? ""}`;
}

/** Whether every cell of a column is a number of the same unit. */
export function isNumeric(cells: string[]): boolean {
  const units = new Set(cells.map(unitOf));
  return units.size === 1 && cells.every((c) => numberOf(c) !== null);
}

/** Compare two cells of a column: by number when the column is numeric, else by text. */
export function compareCells(a: string, b: string, numeric: boolean): number {
  if (numeric) return (numberOf(a) ?? 0) - (numberOf(b) ?? 0);
  return a.localeCompare(b, "zh-Hant");
}

/** How much of the whole a cell says: `85%`, or a mark out of 5, 10 or 100 (`4/5`); null for anything else. */
export function shareOf(text: string): number | null {
  const m = /^(\d+(?:\.\d+)?)\s?(?:%|\/\s?(5|10|100))$/.exec(text.trim());
  if (!m) return null;
  const share = Number(m[1]) / Number(m[2] ?? 100);
  return share <= 1 ? share : null;
}

/** The share of each cell when the whole column says one; null when any does not. */
export function sharesOf(cells: string[]): number[] | null {
  const all = cells.map(shareOf);
  return all.length > 1 && all.every((x) => x !== null) ? all : null;
}

/** A bar chart of more rows than this cannot be read. */
const CHART_ROWS = 20;
/** The first column is a time (a date, a month or a weekday in either language, Q1, Mon, Jan): the chart is a line. */
const TIME =
  /^(\d{4}([-/.\u5e74]\d{1,2})?|\d{1,2}\s?[\u6708\u65e5\u9031]|\d{1,2}[/-]\d{1,2}|Q[1-4]|\u9031[\u4e00\u4e8c\u4e09\u56db\u4e94\u516d\u65e5]|(Mon|Tue|Wed|Thu|Fri|Sat|Sun|Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\.?)/;

/**
 * The table (`head`, `body`) as a ```chart block: its first column names the rows, every column of numbers in the
 * same unit as the first such column is a series. Null when there is nothing to draw.
 */
export function chartOf(head: string[], body: string[][]): string | null {
  if (body.length < 2 || body.length > CHART_ROWS) return null;
  const column = (c: number) => body.map((r) => r[c] ?? "");
  const cols = head
    .map((_, c) => c)
    .filter((c) => c > 0 && isNumeric(column(c)));
  const unit = cols[0] === undefined ? "" : unitOf(column(cols[0])[0] ?? "");
  const same = cols.filter((c) => unitOf(column(c)[0] ?? "") === unit);
  if (same.length === 0) return null;
  const names = column(0).map((n) => n.trim());
  const line = body.length > 2 && names.every((n) => TIME.test(n));
  return JSON.stringify({
    tooltip: { trigger: "axis" },
    legend: same.length > 1 ? {} : undefined,
    xAxis: { type: "category", data: names },
    yAxis: { type: "value", name: unit.replace("|", "") || undefined },
    series: same.map((c) => ({
      name: (head[c] ?? "").trim(),
      type: line ? "line" : "bar",
      data: column(c).map(numberOf),
    })),
  });
}

const flat = (s: string) => s.replace(/[\t\r\n]+/g, " ").trim();

/** Rows as tab-separated text, ready to paste into a spreadsheet. */
export function toTsv(rows: string[][]): string {
  return rows.map((r) => r.map(flat).join("\t")).join("\n");
}

const quote = (s: string) =>
  /[",\n\r]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;

/** Rows as CSV (with a byte-order mark so a spreadsheet reads the Chinese right). */
export function toCsv(rows: string[][]): string {
  return `﻿${rows.map((r) => r.map((c) => quote(flat(c))).join(",")).join("\r\n")}`;
}
