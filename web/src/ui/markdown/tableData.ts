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
