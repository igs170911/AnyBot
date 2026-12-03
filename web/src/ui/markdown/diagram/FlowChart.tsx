/** A flowchart drawn by React Flow with a dagre layout: a viewer, not an editor. */
import {
  Background,
  BackgroundVariant,
  Handle,
  MiniMap,
  type NodeProps,
  Position,
  ReactFlow,
  type ReactFlowInstance,
  useReactFlow,
  useStore,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import { useEffect, useMemo, useRef } from "react";
import Mermaid from "../Mermaid";
import { DiagramFrame } from "./Frame";
import { type FlowNodeType, placeFlow } from "./flowLayout";
import { parseFlow } from "./flowParse";
import { canvasHeight } from "./size";

function FlowNodeView(props: NodeProps<FlowNodeType>) {
  const { data, sourcePosition, targetPosition } = props;
  return (
    <div className={`flow-node ${data.shape}`}>
      <Handle
        type="target"
        position={targetPosition ?? Position.Top}
        isConnectable={false}
      />
      {data.shape === "diamond" ? (
        <svg
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          aria-hidden="true"
        >
          <polygon
            points="50,1 99,50 50,99 1,50"
            vectorEffect="non-scaling-stroke"
          />
        </svg>
      ) : null}
      <span>{data.label}</span>
      <Handle
        type="source"
        position={sourcePosition ?? Position.Bottom}
        isConnectable={false}
      />
    </div>
  );
}

const FIT = { padding: 0.12, maxZoom: 1.2 };

/** Fits the chart again after entering or leaving full screen, or a width change. */
function Refit(props: { full: boolean }) {
  const rf = useReactFlow();
  const width = useStore((s) => s.width);
  const { full } = props;
  useEffect(() => {
    // hidden (source view): nothing to fit until it is shown again
    if (!width) return;
    const id = window.setTimeout(
      () => void rf.fitView({ ...FIT, maxZoom: full ? 2 : FIT.maxZoom }),
      60,
    );
    return () => window.clearTimeout(id);
  }, [full, rf, width]);
  return null;
}

const NODE_TYPES = { flow: FlowNodeView };

/** The chat column is about this wide on a desktop. */
const COLUMN = 680;

/** A mermaid flowchart; what the parser does not know goes to mermaid. */
export default function FlowChart(props: { code: string; lang: string }) {
  const { code, lang } = props;
  const placed = useMemo(() => {
    const flow = parseFlow(code);
    return flow ? placeFlow(flow) : null;
  }, [code]);
  const view = useRef<ReactFlowInstance<FlowNodeType> | null>(null);
  if (!placed) return <Mermaid code={code} />;
  const scale = Math.min(1.2, COLUMN / Math.max(placed.width, 1));
  return (
    <DiagramFrame
      kind="flow"
      code={code}
      lang={lang}
      height={canvasHeight(placed.height * scale + 40, 200)}
      tools={{
        zoomIn: () => void view.current?.zoomIn(),
        zoomOut: () => void view.current?.zoomOut(),
        fit: () => void view.current?.fitView(FIT),
      }}
    >
      {(full) => (
        <ReactFlow<FlowNodeType>
          nodes={placed.nodes}
          edges={placed.edges}
          nodeTypes={NODE_TYPES}
          onInit={(rf) => {
            view.current = rf;
          }}
          fitView
          fitViewOptions={FIT}
          minZoom={0.2}
          maxZoom={3}
          nodesDraggable={false}
          nodesConnectable={false}
          elementsSelectable={false}
          edgesFocusable={false}
          nodesFocusable={false}
          zoomOnScroll={full}
          preventScrolling={full}
          zoomOnDoubleClick={false}
          proOptions={{ hideAttribution: true }}
        >
          <Background variant={BackgroundVariant.Dots} gap={20} size={1} />
          <MiniMap pannable zoomable />
          <Refit full={full} />
        </ReactFlow>
      )}
    </DiagramFrame>
  );
}
