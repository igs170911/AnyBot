import { useEffect, useId, useRef, useState } from "react";
import { DiagramFailed } from "./diagram/Failed";
import { DiagramFrame } from "./diagram/Frame";
import { cssVar, palette, useThemeName } from "./diagram/tokens";

/** Mermaid colours taken from the current theme's variables. */
export function themeVariables(
  theme: string,
): Record<string, string | boolean> {
  const [paper, ink, sub, line, raise, card, amberbg] = [
    "--paper",
    "--ink",
    "--sub",
    "--line",
    "--raise",
    "--card",
    "--amberbg",
  ].map(cssVar) as [string, string, string, string, string, string, string];
  const colors = palette(theme);
  const pies = Object.fromEntries(
    colors.map((c, i) => [`pie${i + 1}`, c] as const),
  );
  const scale = Object.fromEntries(
    colors.map((c, i) => [`cScale${i}`, c] as const),
  );
  return {
    darkMode: theme === "dark",
    background: paper,
    primaryColor: card,
    primaryTextColor: ink,
    primaryBorderColor: sub,
    secondaryColor: raise,
    tertiaryColor: paper,
    lineColor: sub,
    textColor: ink,
    mainBkg: card,
    nodeBorder: sub,
    clusterBkg: raise,
    clusterBorder: line,
    edgeLabelBackground: card,
    noteBkgColor: amberbg,
    noteTextColor: ink,
    noteBorderColor: line,
    actorBkg: card,
    actorBorder: sub,
    actorTextColor: ink,
    actorLineColor: line,
    signalColor: ink,
    signalTextColor: ink,
    labelBoxBkgColor: raise,
    labelBoxBorderColor: line,
    labelTextColor: ink,
    loopTextColor: sub,
    activationBkgColor: raise,
    activationBorderColor: sub,
    sequenceNumberColor: card,
    titleColor: ink,
    sectionBkgColor: raise,
    altSectionBkgColor: card,
    gridColor: line,
    taskBkgColor: colors[1] ?? sub,
    taskBorderColor: colors[1] ?? sub,
    doneTaskBkgColor: colors[2] ?? sub,
    critBkgColor: colors[5] ?? sub,
    todayLineColor: colors[0] ?? sub,
    pieStrokeColor: card,
    pieOuterStrokeColor: line,
    pieTitleTextColor: ink,
    pieSectionTextColor: card,
    pieLegendTextColor: ink,
    ...pies,
    ...scale,
    fontFamily: cssVar("--font-ui") || "sans-serif",
  };
}

type State =
  | { kind: "loading" }
  | { kind: "ok" }
  | { kind: "failed"; why: string };

/** A Mermaid diagram (library loaded on demand); falls back to its source. */
export default function Mermaid({ code }: { code: string }) {
  const id = `mmd${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const box = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<State>({ kind: "loading" });
  const theme = useThemeName();
  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        const { default: mermaid } = await import("mermaid");
        mermaid.initialize({
          startOnLoad: false,
          securityLevel: "strict",
          theme: "base",
          themeVariables: themeVariables(theme),
        });
        const { svg } = await mermaid.render(id, code);
        if (!alive) return;
        if (box.current) box.current.innerHTML = svg;
        setState({ kind: "ok" });
      } catch (e) {
        document.getElementById(`d${id}`)?.remove();
        if (alive)
          setState({ kind: "failed", why: (e as Error)?.message ?? "" });
      }
    })();
    return () => {
      alive = false;
    };
  }, [code, id, theme]);
  if (state.kind === "failed")
    return <DiagramFailed code={code} lang="mermaid" why={state.why} />;
  return (
    <DiagramFrame
      kind="mermaid"
      code={code}
      lang="mermaid"
      loading={state.kind === "loading"}
    >
      {() => (
        <div
          ref={box}
          className="md-mermaid-svg"
          hidden={state.kind !== "ok"}
        />
      )}
    </DiagramFrame>
  );
}
