import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";

/** Widest a page is drawn, in CSS pixels. */
const MAX_WIDTH = 900;

/**
 * A PDF drawn page by page on canvases (pdf.js, loaded on first use). The browser's own
 * viewer in an iframe often shows only the first page on a phone; this works the same everywhere.
 */
export function PdfView({ url }: { url: string }) {
  const t = useT();
  const box = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<"loading" | "ok" | "failed">("loading");
  useEffect(() => {
    let live = true;
    let destroy: (() => void) | undefined;
    setState("loading");
    (async () => {
      try {
        const res = await fetch(url, { credentials: "same-origin" });
        if (!res.ok) throw new Error("read");
        const data = new Uint8Array(await res.arrayBuffer());
        const [pdfjs, worker] = await Promise.all([
          import("pdfjs-dist"),
          import("pdfjs-dist/build/pdf.worker.min.mjs?url"),
        ]);
        pdfjs.GlobalWorkerOptions.workerSrc = worker.default;
        const task = pdfjs.getDocument({ data });
        destroy = () => void task.destroy();
        const doc = await task.promise;
        const host = box.current;
        if (!live || !host) return;
        host.replaceChildren();
        const width = Math.min(host.clientWidth || MAX_WIDTH, MAX_WIDTH);
        const ratio = window.devicePixelRatio || 1;
        setState("ok");
        for (let n = 1; n <= doc.numPages && live; n++) {
          const page = await doc.getPage(n);
          const base = page.getViewport({ scale: 1 });
          const viewport = page.getViewport({
            scale: (width / base.width) * ratio,
          });
          const canvas = document.createElement("canvas");
          canvas.className = "fp-pdf-page";
          canvas.width = Math.floor(viewport.width);
          canvas.height = Math.floor(viewport.height);
          canvas.style.width = `${width}px`;
          canvas.setAttribute("aria-label", t("outputs.preview.slide", { n }));
          host.appendChild(canvas);
          await page.render({ canvas, viewport }).promise;
        }
      } catch {
        if (live) setState("failed");
      }
    })();
    return () => {
      live = false;
      destroy?.();
    };
  }, [url, t]);
  return (
    <>
      {state === "loading" && (
        <p className="fp-none">{t("outputs.preview.loading")}</p>
      )}
      {state === "failed" && (
        <p className="fp-none">{t("outputs.preview.failed")}</p>
      )}
      <div ref={box} className="fp-pdf" hidden={state === "failed"} />
    </>
  );
}
