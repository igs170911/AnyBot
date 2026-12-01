import { Code, Workflow } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { CodeBlock } from "./CodeBlock";

const VARS = [
  "--paper",
  "--ink",
  "--sub",
  "--line",
  "--raise",
  "--acc",
  "--card",
];

function cssVar(name: string): string {
  return getComputedStyle(document.documentElement)
    .getPropertyValue(name)
    .trim();
}

/** Mermaid colours taken from the current theme's variables. */
export function themeVariables(
  theme: string,
): Record<string, string | boolean> {
  const [paper, ink, sub, line, raise, acc, card] = VARS.map(cssVar) as [
    string,
    string,
    string,
    string,
    string,
    string,
    string,
  ];
  return {
    darkMode: theme === "dark",
    background: paper,
    primaryColor: raise,
    primaryTextColor: ink,
    primaryBorderColor: line,
    secondaryColor: card,
    tertiaryColor: paper,
    lineColor: sub,
    textColor: ink,
    mainBkg: raise,
    nodeBorder: line,
    clusterBkg: card,
    clusterBorder: line,
    edgeLabelBackground: paper,
    noteBkgColor: card,
    noteTextColor: ink,
    actorBkg: raise,
    actorBorder: line,
    signalColor: ink,
    labelBoxBkgColor: raise,
    titleColor: ink,
    pie1: acc,
    fontFamily: "Noto Sans CJK TC, Noto Sans TC, sans-serif",
  };
}

const readTheme = () => document.documentElement.dataset.theme ?? "";

function useThemeName(): string {
  const [name, setName] = useState(readTheme);
  useEffect(() => {
    const obs = new MutationObserver(() => setName(readTheme()));
    obs.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["data-theme"],
    });
    return () => obs.disconnect();
  }, []);
  return name;
}

type State = "loading" | "ok" | "failed";

/** A Mermaid diagram (library loaded on demand); falls back to its source. */
export function Mermaid({ code }: { code: string }) {
  const id = `mmd${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const box = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<State>("loading");
  const [source, setSource] = useState(false);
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
        setState("ok");
      } catch {
        document.getElementById(`d${id}`)?.remove();
        if (alive) setState("failed");
      }
    })();
    return () => {
      alive = false;
    };
  }, [code, id, theme]);
  if (state === "failed") {
    return (
      <div className="md-mermaid-failed">
        <CodeBlock code={code} lang="mermaid" />
        <p className="md-note">圖畫不出來</p>
      </div>
    );
  }
  return (
    <div className="md-mermaid">
      <button
        type="button"
        className="md-copy md-mermaid-toggle"
        aria-label={source ? "看圖" : "看原始碼"}
        onClick={() => setSource(!source)}
      >
        {source ? <Workflow size={13} /> : <Code size={13} />}
        <span>{source ? "圖" : "原始碼"}</span>
      </button>
      {source ? <CodeBlock code={code} lang="mermaid" /> : null}
      <div
        ref={box}
        className="md-mermaid-svg"
        hidden={source || state !== "ok"}
      />
      {state === "loading" && !source ? (
        <p className="md-note">畫圖中…</p>
      ) : null}
    </div>
  );
}
