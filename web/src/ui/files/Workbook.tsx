import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { Segmented } from "../Segmented";
import { Table } from "./Table";

/** One sheet as the server reads it (`?table=1&sheet=n`). */
export type SheetData = {
  sheets: string[];
  sheet: number;
  rows: string[][];
  total_rows: number;
  total_cols: number;
  max_rows: number;
  max_cols: number;
};

/** The address of sheet `n` of the workbook at `url`. */
export function sheetUrl(url: string, n: number): string {
  return `${url}${url.includes("?") ? "&" : "?"}table=1&sheet=${n}`;
}

/** An Excel file as a table with a tab for each sheet; a big sheet is cut and says so. */
export function Workbook({ url }: { url: string }) {
  const t = useT();
  const [at, setAt] = useState(0);
  // undefined: loading; null: could not be read
  const [data, setData] = useState<SheetData | null | undefined>(undefined);
  useEffect(() => {
    let live = true;
    setData(undefined);
    fetch(sheetUrl(url, at), { credentials: "same-origin" })
      .then((r) => (r.ok ? (r.json() as Promise<SheetData>) : null))
      .then((d) => live && setData(d))
      .catch(() => live && setData(null));
    return () => {
      live = false;
    };
  }, [url, at]);
  if (data === undefined)
    return <p className="fp-none">{t("outputs.preview.loading")}</p>;
  if (data === null)
    return <p className="fp-none">{t("outputs.preview.failed")}</p>;
  const capped =
    data.total_rows > data.rows.length ||
    data.total_cols > (data.rows[0]?.length ?? 0);
  return (
    <div className="fp-book">
      {data.sheets.length > 1 && (
        <div className="fp-sheets">
          <Segmented
            label={t("outputs.preview.sheets")}
            value={String(data.sheet)}
            options={data.sheets.map((name, i) => ({
              value: String(i),
              label: name,
            }))}
            onChange={(v) => setAt(Number(v))}
          />
        </div>
      )}
      <Table rows={data.rows} />
      {capped && (
        <p className="fp-capped">
          {t("outputs.preview.capped", {
            rows: data.rows.length,
            cols: data.rows[0]?.length ?? 0,
            total: data.total_rows,
            allCols: data.total_cols,
          })}
        </p>
      )}
    </div>
  );
}
