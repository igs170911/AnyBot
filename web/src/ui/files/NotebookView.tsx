import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { CodeBlock } from "../markdown/CodeBlock";
import { Markdown } from "../markdown/Markdown";
import type { Notebook } from "./notebook";
import { parseNotebook } from "./notebook";

/** Cells and outputs carry their position as an id: a notebook never reorders. */
function numbered<T>(items: T[]): { n: number; v: T }[] {
  return items.map((v, n) => ({ n, v }));
}

/** A notebook's cells in order: Markdown drawn, code coloured, with text and picture outputs under it. */
export function NotebookView({ url }: { url: string }) {
  const t = useT();
  // undefined: loading; null: could not be read
  const [nb, setNb] = useState<Notebook | null | undefined>(undefined);
  useEffect(() => {
    let live = true;
    setNb(undefined);
    fetch(url, { credentials: "same-origin" })
      .then((r) => (r.ok ? r.text() : null))
      .then((s) => live && setNb(s === null ? null : parseNotebook(s)))
      .catch(() => live && setNb(null));
    return () => {
      live = false;
    };
  }, [url]);
  if (nb === undefined)
    return <p className="fp-none">{t("outputs.preview.loading")}</p>;
  if (nb === null)
    return <p className="fp-none">{t("outputs.preview.failed")}</p>;
  if (nb.cells.length === 0)
    return <p className="fp-none">{t("outputs.preview.notebookEmpty")}</p>;
  return (
    <div className="fp-nb">
      {numbered(nb.cells).map(({ n, v: cell }) =>
        cell.kind === "markdown" ? (
          <div key={n} className="fp-md">
            <Markdown text={cell.text} />
          </div>
        ) : (
          <div key={n} className="fp-nb-code">
            <CodeBlock code={cell.text} lang={nb.lang} />
            {numbered(cell.outputs).map(({ n: k, v: out }) =>
              out.kind === "image" ? (
                <img key={k} className="fp-image" src={out.src} alt="" />
              ) : (
                <pre key={k} className="fp-nb-out">
                  {out.text}
                </pre>
              ),
            )}
          </div>
        ),
      )}
    </div>
  );
}
