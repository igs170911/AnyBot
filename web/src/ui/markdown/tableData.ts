/** The number in a cell such as `$1,200`, `98%` or `−3`; null when it is not one. */
export function numberOf(text: string): number | null {
  const t = text.trim();
  if (!/^[-+−]?[$¥€]?\d[\d,]*(\.\d+)?%?$/.test(t)) return null;
  const n = Number(t.replace(/[$¥€,%]/g, "").replace("−", "-"));
  return Number.isNaN(n) ? null : n;
}

/** Whether every cell of a column is a number. */
export function isNumeric(cells: string[]): boolean {
  return cells.length > 0 && cells.every((c) => numberOf(c) !== null);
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
