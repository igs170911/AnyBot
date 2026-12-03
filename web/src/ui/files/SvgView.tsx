import { useEffect, useState } from "react";
import { DiagramFrame } from "../markdown/diagram/Frame";
import type { Previewable } from "./FilePreview";

/** An SVG drawn as a picture (an <img> never runs its scripts); its source is behind 原始碼. */
export function SvgView({ f }: { f: Previewable }) {
  const [code, setCode] = useState("");
  useEffect(() => {
    let live = true;
    fetch(f.viewUrl, { credentials: "same-origin" })
      .then((r) => (r.ok ? r.text() : ""))
      .then((s) => live && setCode(s))
      .catch(() => live && setCode(""));
    return () => {
      live = false;
    };
  }, [f.viewUrl]);
  return (
    <DiagramFrame kind="mermaid" code={code} lang="xml">
      {() => <img className="fp-image" src={f.viewUrl} alt={f.name} />}
    </DiagramFrame>
  );
}
