import { useEffect, useState } from "react";
import { useT } from "../../i18n";

/** What the server says of an Office file (`?office=1`). */
export type OfficeInfo = {
  pdf: boolean;
  reason?: "no_converter" | "failed";
  slides?: { title: string; lines: string[] }[] | null;
};

/** The address of the Office answer `mode` (`1` for how to show it, `pdf` for the PDF). */
export function officeUrl(url: string, mode: "1" | "pdf"): string {
  return `${url}${url.includes("?") ? "&" : "?"}office=${mode}`;
}

/** Slides numbered once, so each has a key of its own. */
function numbered<T>(items: T[]): { n: number; item: T }[] {
  return items.map((item, n) => ({ n, item }));
}

/**
 * A presentation or document the browser cannot draw: LibreOffice on the host turns it
 * into a PDF (shown like any PDF); without it the server lists the text of each page.
 */
export function OfficeView({ url }: { url: string }) {
  const t = useT();
  // undefined: loading; null: could not be read
  const [info, setInfo] = useState<OfficeInfo | null | undefined>(undefined);
  useEffect(() => {
    let live = true;
    setInfo(undefined);
    fetch(officeUrl(url, "1"), { credentials: "same-origin" })
      .then((r) => (r.ok ? (r.json() as Promise<OfficeInfo>) : null))
      .then((d) => live && setInfo(d))
      .catch(() => live && setInfo(null));
    return () => {
      live = false;
    };
  }, [url]);
  if (info === undefined)
    return <p className="fp-none">{t("outputs.preview.loading")}</p>;
  if (info === null)
    return <p className="fp-none">{t("outputs.preview.failed")}</p>;
  if (info.pdf)
    return (
      <iframe className="fp-frame" src={officeUrl(url, "pdf")} title="office" />
    );
  if (!info.slides || info.slides.length === 0)
    return <p className="fp-none">{t("outputs.preview.none")}</p>;
  return (
    <div className="fp-slides">
      <p className="fp-capped">{t("outputs.preview.officeText")}</p>
      <ol>
        {numbered(info.slides).map(({ n, item }) => (
          <li key={n}>
            <span className="fp-slide-n">
              {t("outputs.preview.slide", { n: n + 1 })}
            </span>
            <b>{item.title || t("outputs.preview.untitled")}</b>
            {numbered(item.lines).map((l) => (
              <p key={l.n}>{l.item}</p>
            ))}
          </li>
        ))}
      </ol>
    </div>
  );
}
