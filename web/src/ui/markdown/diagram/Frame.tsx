import {
  AppWindow,
  ChartColumn,
  Code,
  ImageDown,
  LayoutDashboard,
  type LucideIcon,
  Maximize2,
  Minimize2,
  Network,
  Scan,
  Shapes,
  Workflow,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { type ReactNode, useCallback, useEffect, useState } from "react";
import { type Key, useT } from "../../../i18n";
import { isEscape } from "../../../lib/ime";
import { CodeBlock } from "../CodeBlock";
import { CopyButton } from "../CopyButton";
import type { DiagramKind } from "./kind";
import "./diagram.css";

/** What the bar's zoom / fit / save buttons do; a missing one is not shown. */
export type FrameTools = {
  zoomIn?: () => void;
  zoomOut?: () => void;
  fit?: () => void;
  save?: () => void;
};

/** What a frame can hold: the drawn blocks, the interactive widget and the screen of an MCP App. */
export type FrameKind = DiagramKind | "widget" | "mcp-app";

const LOOK: Record<FrameKind, [LucideIcon, Key]> = {
  mindmap: [Network, "ui.md.mindmap"],
  flow: [Workflow, "ui.md.flowchart"],
  chart: [ChartColumn, "ui.md.chart"],
  mermaid: [Shapes, "ui.md.diagram"],
  widget: [LayoutDashboard, "ui.md.widget"],
  "mcp-app": [AppWindow, "ui.md.app"],
};

function ToolButton(props: {
  icon: LucideIcon;
  label: string;
  onClick: () => void;
}) {
  const Icon = props.icon;
  return (
    <button
      type="button"
      className="md-copy md-diagram-tool"
      aria-label={props.label}
      title={props.label}
      onClick={props.onClick}
    >
      <Icon size={14} />
    </button>
  );
}

/**
 * The card every drawn block sits in: a bar with the kind, zoom tools,
 * 原始碼 and copy, and a full-screen view (Esc leaves it).
 */
export function DiagramFrame(props: {
  kind: FrameKind;
  code: string;
  lang: string;
  /** The canvas height when not full screen; the content's own when left out. */
  height?: number;
  loading?: boolean;
  tools?: FrameTools;
  /** The bar's title instead of the kind's name. */
  label?: string;
  /** The content brings its own cards: no box around it, and the bar waits below. */
  bare?: boolean;
  /** No 原始碼 and copy buttons (a page that is not the Bot's writing). */
  noSource?: boolean;
  /** Full screen, when the owner decides it (else the frame keeps it itself). */
  full?: boolean;
  onFull?: (full: boolean) => void;
  children: (full: boolean) => ReactNode;
}) {
  const t = useT();
  const { kind, code, lang, tools = {} } = props;
  const [source, setSource] = useState(false);
  const [ownFull, setOwnFull] = useState(false);
  const full = props.full ?? ownFull;
  const { onFull } = props;
  const setFull = useCallback(
    (f: boolean) => (onFull ? onFull(f) : setOwnFull(f)),
    [onFull],
  );
  useEffect(() => {
    if (!full) return;
    const key = (e: KeyboardEvent) => isEscape(e) && setFull(false);
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [full, setFull]);
  const [Icon, title] = LOOK[kind];
  const show = !source;
  return (
    <figure
      className={`md-diagram ${kind}${full ? " full" : ""}${props.bare && !full && !source ? " bare" : ""}`}
      aria-label={props.label ?? t(title)}
    >
      <div className="md-diagram-bar">
        <span className="md-diagram-title">
          <Icon size={14} />
          {props.label ?? t(title)}
        </span>
        <span className="md-diagram-tools">
          {show && tools.zoomOut ? (
            <ToolButton
              icon={ZoomOut}
              label={t("ui.md.zoomOut")}
              onClick={tools.zoomOut}
            />
          ) : null}
          {show && tools.zoomIn ? (
            <ToolButton
              icon={ZoomIn}
              label={t("ui.md.zoomIn")}
              onClick={tools.zoomIn}
            />
          ) : null}
          {show && tools.fit ? (
            <ToolButton
              icon={Scan}
              label={t("ui.md.fit")}
              onClick={tools.fit}
            />
          ) : null}
          {show && tools.save ? (
            <ToolButton
              icon={ImageDown}
              label={t("ui.md.saveImage")}
              onClick={tools.save}
            />
          ) : null}
          <ToolButton
            icon={full ? Minimize2 : Maximize2}
            label={full ? t("ui.md.exitFullscreen") : t("ui.md.fullscreen")}
            onClick={() => setFull(!full)}
          />
          {props.noSource ? null : (
            <>
              <button
                type="button"
                className="md-copy md-diagram-source"
                aria-label={
                  source ? t("ui.md.viewDiagram") : t("ui.md.viewSource")
                }
                onClick={() => setSource(!source)}
              >
                {source ? <Icon size={13} /> : <Code size={13} />}
                <span>{source ? t("ui.md.diagram") : t("ui.md.source")}</span>
              </button>
              <CopyButton getText={() => code} />
            </>
          )}
        </span>
      </div>
      {source ? <CodeBlock code={code} lang={lang} /> : null}
      <div
        className="md-diagram-canvas"
        hidden={source}
        style={
          full || props.height === undefined
            ? undefined
            : { height: props.height }
        }
      >
        {props.children(full)}
      </div>
      {props.loading && show ? (
        <p className="md-note md-diagram-loading">
          {t("ui.md.mermaidLoading")}
        </p>
      ) : null}
    </figure>
  );
}
