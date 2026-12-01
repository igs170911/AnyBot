import type { ReactNode } from "react";
import { useLayoutEffect, useRef } from "react";
import { CopyButton } from "./CopyButton";

const NUMBER = /^[-+−]?[$¥€]?\d[\d,]*(\.\d+)?%?$/;

function rowsOf(table: HTMLTableElement): HTMLTableRowElement[] {
  return Array.from(table.rows);
}

/** A table in a box that scrolls sideways; number columns sit on the right. */
export function Table({ children }: { children?: ReactNode }) {
  const ref = useRef<HTMLTableElement>(null);
  useLayoutEffect(() => {
    const table = ref.current;
    if (!table) return;
    const rows = rowsOf(table);
    const body = rows.filter((r) => r.parentElement?.tagName !== "THEAD");
    const cols = Math.max(0, ...rows.map((r) => r.cells.length));
    for (let c = 0; c < cols; c++) {
      const cells = body.map((r) => r.cells[c]).filter((x) => x !== undefined);
      const numeric =
        cells.length > 0 &&
        cells.every((x) => NUMBER.test((x.textContent ?? "").trim()));
      for (const r of rows) {
        const cell = r.cells[c];
        if (cell) cell.dataset.num = numeric ? "1" : "";
      }
    }
  });
  const tsv = () =>
    rowsOf(ref.current as HTMLTableElement)
      .map((r) =>
        Array.from(r.cells)
          .map((c) => (c.textContent ?? "").replace(/[\t\r\n]+/g, " ").trim())
          .join("\t"),
      )
      .join("\n");
  return (
    <div className="md-table">
      <CopyButton getText={tsv} className="md-table-copy" />
      <div className="md-table-scroll">
        <table ref={ref}>{children}</table>
      </div>
    </div>
  );
}
