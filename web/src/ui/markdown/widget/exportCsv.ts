import { toCsv } from "../tableData";

// The sandbox may propose rows, never a file name, URL or executable action.
export function widgetCsv(rows: unknown): string | null {
  if (!Array.isArray(rows) || !rows.length || rows.length > 10000) return null;
  const clean: string[][] = [];
  let left = 2_000_000;
  for (const row of rows) {
    if (!Array.isArray(row) || row.length > 256) return null;
    const line: string[] = [];
    for (const cell of row) {
      if (typeof cell !== "string") return null;
      left -= cell.length + 8;
      if (left < 0) return null;
      const s = cell.trim();
      line.push(
        /^[=+@-]/.test(s) && !/^[-+]?(?:\d+\.?\d*|\.\d+)$/.test(s)
          ? `'${s}`
          : s,
      );
    }
    clean.push(line);
  }
  return toCsv(clean);
}

export function saveCsv(csv: string) {
  const a = document.createElement("a");
  const url = URL.createObjectURL(
    new Blob([csv], { type: "text/csv;charset=utf-8" }),
  );
  a.href = url;
  a.download = "anybot.csv";
  a.click();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
}
