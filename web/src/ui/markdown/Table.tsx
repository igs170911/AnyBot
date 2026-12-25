import {
  ArrowDown,
  ArrowUp,
  ChartColumn,
  Download,
  Table2,
} from "lucide-react";
import type { ReactNode } from "react";
import {
  createContext,
  useCallback,
  useContext,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { useT } from "../../i18n";
import { CopyButton } from "./CopyButton";
import { Diagram } from "./diagram/Diagram";
import {
  chartOf,
  compareCells,
  isNumeric,
  sharesOf,
  toCsv,
  toTsv,
} from "./tableData";

type Sort = { col: number; dir: "asc" | "desc" } | null;

const SortContext = createContext<{
  sort: Sort;
  press: (col: number) => void;
}>({ sort: null, press: () => {} });

const cellText = (c: HTMLTableCellElement) => c.textContent ?? "";

/** A header cell that sorts its column when pressed. */
export function Th({ children }: { children?: ReactNode }) {
  const t = useT();
  const { sort, press } = useContext(SortContext);
  const ref = useRef<HTMLTableCellElement>(null);
  const col = () => ref.current?.cellIndex ?? 0;
  const mine = sort !== null && sort.col === ref.current?.cellIndex;
  return (
    <th
      ref={ref}
      aria-sort={
        mine ? (sort?.dir === "asc" ? "ascending" : "descending") : undefined
      }
    >
      <button
        type="button"
        className="md-sort"
        title={t("ui.md.tableSort")}
        onClick={() => press(col())}
      >
        {children}
        <span className={mine ? "md-arrow on" : "md-arrow"}>
          {mine && sort?.dir === "desc" ? (
            <ArrowDown size={12} />
          ) : (
            <ArrowUp size={12} />
          )}
        </span>
      </button>
    </th>
  );
}

/** A column with a cell longer than this is read, not glanced at: it keeps room for words. */
const LONG = 12;

/** A table as a card: title row, sticky header, sortable columns, copy, CSV. */
export function Table({ children }: { children?: ReactNode }) {
  const t = useT();
  const ref = useRef<HTMLTableElement>(null);
  const [sort, setSort] = useState<Sort>(null);
  const [rowCount, setRowCount] = useState(0);
  // the same numbers as a picture: the page draws it, the Bot wrote nothing for it
  const [chart, setChart] = useState<string | null>(null);
  const [drawn, setDrawn] = useState(false);
  useLayoutEffect(() => {
    const table = ref.current;
    if (!table) return;
    const rows = Array.from(table.rows);
    const body = rows.filter((r) => r.parentElement?.tagName !== "THEAD");
    for (const [i, r] of body.entries()) if (!r.dataset.i) r.dataset.i = `${i}`;
    setRowCount(body.length);
    const cols = Math.max(0, ...rows.map((r) => r.cells.length));
    for (let c = 0; c < cols; c++) {
      const cells = body.map((r) => r.cells[c]).filter((x) => x !== undefined);
      const numeric = isNumeric(cells.map(cellText));
      const shares = c > 0 ? sharesOf(cells.map(cellText)) : null;
      for (const [i, cell] of cells.entries()) {
        const share = shares?.[i];
        if (share === undefined) delete cell.dataset.share;
        else {
          cell.dataset.share = "1";
          cell.style.setProperty("--share", `${share}`);
        }
      }
      const long = !numeric && cells.some((x) => cellText(x).length > LONG);
      for (const r of rows) {
        const cell = r.cells[c];
        if (!cell) continue;
        cell.dataset.num = numeric ? "1" : "";
        cell.dataset.long = long ? "1" : "";
      }
    }
    const head = rows.find((r) => r.parentElement?.tagName === "THEAD");
    const words = (r: HTMLTableRowElement) => Array.from(r.cells).map(cellText);
    // in the order it was written, whatever it is sorted by now
    const written = [...body].sort(
      (a, b) => Number(a.dataset.i) - Number(b.dataset.i),
    );
    setChart(head ? chartOf(words(head), written.map(words)) : null);
  });
  const grid = useCallback(
    () =>
      Array.from(ref.current?.rows ?? []).map((r) =>
        Array.from(r.cells).map(cellText),
      ),
    [],
  );
  // View only: the rows move, the message text never changes.
  const apply = (next: Sort) => {
    const tbody = ref.current?.tBodies[0];
    if (!tbody) return;
    const rows = Array.from(tbody.rows);
    const at = (r: HTMLTableRowElement) => Number(r.dataset.i ?? 0);
    if (next === null) rows.sort((a, b) => at(a) - at(b));
    else {
      const numeric = isNumeric(
        rows.map((r) => cellText(r.cells[next.col] as HTMLTableCellElement)),
      );
      const sign = next.dir === "asc" ? 1 : -1;
      rows.sort(
        (a, b) =>
          sign *
            compareCells(
              cellText(a.cells[next.col] as HTMLTableCellElement),
              cellText(b.cells[next.col] as HTMLTableCellElement),
              numeric,
            ) || at(a) - at(b),
      );
    }
    for (const r of rows) tbody.appendChild(r);
    setSort(next);
  };
  const press = (col: number) => {
    if (sort?.col !== col) apply({ col, dir: "asc" });
    else if (sort.dir === "asc") apply({ col, dir: "desc" });
    else apply(null);
  };
  const download = () => {
    const url = URL.createObjectURL(
      new Blob([toCsv(grid())], { type: "text/csv;charset=utf-8" }),
    );
    const a = document.createElement("a");
    a.href = url;
    a.download = "table.csv";
    a.click();
    URL.revokeObjectURL(url);
  };
  return (
    <div className="md-table">
      <div className="md-table-bar">
        <span className="md-table-title">
          <Table2 size={14} />
          {t("ui.md.tableRows", { rows: rowCount })}
        </span>
        <span className="md-table-tools">
          {chart ? (
            <button
              type="button"
              className="md-copy md-chart-btn"
              aria-pressed={drawn}
              onClick={() => setDrawn(!drawn)}
            >
              <ChartColumn size={13} />
              <span>{t("ui.md.tableChart")}</span>
            </button>
          ) : null}
          <CopyButton getText={() => toTsv(grid())} className="md-table-copy" />
          <button type="button" className="md-copy md-csv" onClick={download}>
            <Download size={13} />
            <span>CSV</span>
          </button>
        </span>
      </div>
      <div className="md-table-scroll">
        <SortContext.Provider value={{ sort, press }}>
          <table ref={ref}>{children}</table>
        </SortContext.Provider>
      </div>
      {drawn && chart ? (
        <div className="md-table-chart">
          <Diagram kind="chart" code={chart} lang="chart" />
        </div>
      ) : null}
    </div>
  );
}
