import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { humanBytes } from "../../lib/activityState";
import { Table } from "./Table";

/** What the server lists of a zip (`?zip=1`). */
type Listing = {
  entries: { name: string; size: number; dir: boolean }[];
  total: number;
  size: number;
};

/** The address of a zip's listing. */
export function zipUrl(url: string): string {
  return `${url}${url.includes("?") ? "&" : "?"}zip=1`;
}

/** The files inside a zip, by name and size; nothing is unpacked. */
export function ZipView({ url }: { url: string }) {
  const t = useT();
  // undefined: loading; null: could not be read
  const [data, setData] = useState<Listing | null | undefined>(undefined);
  useEffect(() => {
    let live = true;
    setData(undefined);
    fetch(zipUrl(url), { credentials: "same-origin" })
      .then((r) => (r.ok ? (r.json() as Promise<Listing>) : null))
      .then((d) => live && setData(d))
      .catch(() => live && setData(null));
    return () => {
      live = false;
    };
  }, [url]);
  if (data === undefined)
    return <p className="fp-none">{t("outputs.preview.loading")}</p>;
  if (data === null)
    return <p className="fp-none">{t("outputs.preview.failed")}</p>;
  const rows = [
    [t("outputs.preview.zipName"), t("outputs.preview.zipSize")],
    ...data.entries.map((e) => [e.name, e.dir ? "" : humanBytes(e.size)]),
  ];
  const cut = data.total > data.entries.length;
  return (
    <div className="fp-book">
      <Table rows={rows} />
      <p className="fp-capped">
        {cut
          ? t("outputs.preview.zipCount", {
              total: data.total,
              shown: data.entries.length,
            })
          : t("outputs.preview.zipTotal", {
              total: data.total,
              size: humanBytes(data.size),
            })}
      </p>
    </div>
  );
}
