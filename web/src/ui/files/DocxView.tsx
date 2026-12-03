import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";

/** A Word file drawn page by page; the library is loaded the first time one is opened. */
export function DocxView({ url }: { url: string }) {
  const t = useT();
  const box = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<"loading" | "ok" | "failed">("loading");
  useEffect(() => {
    let live = true;
    setState("loading");
    (async () => {
      try {
        const res = await fetch(url, { credentials: "same-origin" });
        if (!res.ok) throw new Error("read");
        const data = await res.arrayBuffer();
        const { renderAsync } = await import("docx-preview");
        if (!live || !box.current) return;
        box.current.replaceChildren();
        await renderAsync(data, box.current, box.current, {
          className: "docx",
          inWrapper: true,
          ignoreWidth: false,
          breakPages: true,
        });
        if (live) setState("ok");
      } catch {
        if (live) setState("failed");
      }
    })();
    return () => {
      live = false;
    };
  }, [url]);
  return (
    <>
      {state === "loading" && (
        <p className="fp-none">{t("outputs.preview.loading")}</p>
      )}
      {state === "failed" && (
        <p className="fp-none">{t("outputs.preview.failed")}</p>
      )}
      <div ref={box} className="fp-docx" hidden={state !== "ok"} />
    </>
  );
}
