/** A mind map drawn by markmap: click a node to fold it, drag to move, zoom. */

import type { IPureNode } from "markmap-common";
import { Transformer } from "markmap-lib/no-plugins";
import { Markmap } from "markmap-view";
import { type RefObject, useEffect, useMemo, useRef } from "react";
import { DiagramFailed } from "./Failed";
import { DiagramFrame } from "./Frame";
import { mindmapToOutline } from "./mindmapOutline";
import { canvasHeight } from "./size";
import { palette, useThemeName } from "./tokens";

type Parsed = { root: IPureNode; leaves: number } | { error: string };

/** Space inside a mind-map node, in the library's own units. */
const NODE_PAD = 10;

function leaves(n: IPureNode): number {
  return n.children?.length ? n.children.reduce((s, c) => s + leaves(c), 0) : 1;
}

/** The tree for an outline; raw HTML in it is shown as text, never run. */
export function parseOutline(outline: string): Parsed {
  try {
    const tr = new Transformer([]);
    tr.md.set({ html: false });
    const { root } = tr.transform(outline);
    if (!root.content && !root.children?.length) return { error: "empty" };
    return { root, leaves: leaves(root) };
  } catch (e) {
    return { error: (e as Error).message };
  }
}

/** Branch colour: every top-level branch keeps one token colour. */
function colorOf(colors: string[]) {
  return (node: { state?: { path?: string } }) => {
    const branch = Number(node.state?.path?.split(".")[1] ?? 0);
    return colors[branch % colors.length] ?? "";
  };
}

function MindCanvas(props: {
  root: IPureNode;
  full: boolean;
  view: RefObject<Markmap | null>;
}) {
  const { root, full, view } = props;
  const svg = useRef<SVGSVGElement>(null);
  const fullRef = useRef(full);
  fullRef.current = full;
  const theme = useThemeName();
  useEffect(() => {
    if (!svg.current) return;
    const mm = Markmap.create(svg.current, {
      autoFit: false,
      maxInitialScale: 1.25,
      duration: 300,
      maxWidth: 280,
      paddingX: NODE_PAD,
      spacingVertical: 10,
      spacingHorizontal: 72,
      lineWidth: (n) => Math.max(1.5, 4 - (n.state?.depth ?? 0) * 0.8),
    });
    // a plain wheel scrolls the chat; Ctrl (or a pinch) or full screen zooms
    mm.zoom.filter((e: MouseEvent) =>
      e.type === "wheel"
        ? fullRef.current || e.ctrlKey
        : !e.ctrlKey && !e.button,
    );
    view.current = mm;
    const box = svg.current;
    const ro = new ResizeObserver(() => {
      if (box.clientWidth) void mm.fit();
    });
    ro.observe(box);
    return () => {
      ro.disconnect();
      mm.destroy();
      view.current = null;
    };
  }, [view]);
  useEffect(() => {
    const mm = view.current;
    if (!mm) return;
    mm.setOptions({ color: colorOf(palette(theme)) });
    void mm.setData(root).then(() => mm.fit());
  }, [root, theme, view]);
  return <svg ref={svg} className="markmap" data-theme-name={theme} />;
}

/** A ```markmap outline, or a mermaid mindmap turned into one. */
export default function MindMap(props: { code: string; lang: string }) {
  const { code, lang } = props;
  const parsed = useMemo(
    () => parseOutline(lang === "mermaid" ? mindmapToOutline(code) : code),
    [code, lang],
  );
  const view = useRef<Markmap | null>(null);
  if ("error" in parsed)
    return <DiagramFailed code={code} lang={lang} why={parsed.error} />;
  return (
    <DiagramFrame
      kind="mindmap"
      code={code}
      lang={lang}
      height={canvasHeight(parsed.leaves * 34 + 48, 240)}
      tools={{
        zoomIn: () => void view.current?.rescale(1.25),
        zoomOut: () => void view.current?.rescale(0.8),
        fit: () => void view.current?.fit(),
      }}
    >
      {(full) => <MindCanvas root={parsed.root} full={full} view={view} />}
    </DiagramFrame>
  );
}
